//! Trial and license commands for the UI. All rules live in `ceevee-license`.

use std::sync::Arc;

use ceevee_license::{
    anchor, api, key, machine, status::Problem, HttpApi, LicenseError, LicenseService, Status,
    Verifier,
};
use chrono::Utc;
use serde::Serialize;
use specta::Type;
use tauri::Manager;

pub type Service = LicenseService<HttpApi, Box<dyn ceevee_license::Anchor>>;

/// Build the service and, in the background, record the trial start and ask
/// turtlebox.studio for the trial token (quietly skipped when offline).
pub fn setup(app: &tauri::App, db: ceevee_db::Db) {
    let svc = Arc::new(LicenseService::new(
        db,
        HttpApi::default(),
        anchor::platform(),
        Verifier::compiled(),
        machine::current(),
        env!("CARGO_PKG_VERSION"),
    ));
    app.manage(svc.clone());
    tauri::async_runtime::spawn(async move {
        if let Err(e) = svc.status(Utc::now()).await {
            tracing::warn!("license status failed: {e}");
        }
        svc.fetch_trial_token().await;
    });
}

/// What the license screen and the banner need.
#[derive(Debug, Clone, Serialize, Type)]
pub struct LicenseView {
    /// `trial`, `expired` or `licensed`.
    pub state: String,
    pub days_left: Option<u32>,
    pub ends_at: Option<String>,
    pub key_hint: Option<String>,
    pub seats: Option<u32>,
    /// True when the app may only view and export.
    pub read_only: bool,
    /// Why a stored license was not used, in plain words.
    pub note: Option<String>,
    /// True in the Mac App Store version: Buy and Restore go through the App Store, and there is no key to enter.
    pub store: bool,
}

fn view(r: ceevee_license::service::Report) -> LicenseView {
    let read_only = r.status.read_only();
    let note = r.problem.map(|p| {
        match p {
            Problem::BadSignature => LicenseError::BadSignature,
            Problem::WrongMachine => LicenseError::WrongMachine,
            Problem::WrongVersion => LicenseError::WrongVersion,
        }
        .to_string()
    });
    let mut v = LicenseView {
        state: "trial".into(),
        days_left: None,
        ends_at: None,
        key_hint: None,
        seats: None,
        read_only,
        note,
        store: cfg!(feature = "mas"),
    };
    match r.status {
        Status::NotStarted => {}
        Status::Trial { ends_at, days_left } => {
            v.days_left = Some(days_left);
            v.ends_at = Some(ends_at.to_rfc3339());
        }
        Status::Expired { ended_at } => {
            v.state = "expired".into();
            v.ends_at = Some(ended_at.to_rfc3339());
        }
        Status::Licensed { key, seats } => {
            v.state = "licensed".into();
            v.key_hint = Some(if key == ceevee_license::status::STORE_KEY {
                "App Store purchase".into()
            } else {
                key::hint(&key)
            });
            v.seats = Some(seats);
        }
    }
    v
}

fn err(e: LicenseError) -> String {
    e.to_string()
}

/// Where the person stands: trial days left, expired (read-only) or licensed.
#[tauri::command]
#[specta::specta]
pub async fn license_status(svc: tauri::State<'_, Arc<Service>>) -> Result<LicenseView, String> {
    svc.status(Utc::now()).await.map(view).map_err(err)
}

/// Activate a license key on this computer.
#[tauri::command]
#[specta::specta]
pub async fn activate_license(
    svc: tauri::State<'_, Arc<Service>>,
    key: String,
) -> Result<LicenseView, String> {
    svc.activate(&key, Utc::now()).await.map(view).map_err(err)
}

/// Free this computer's seat and remove the license from it.
#[tauri::command]
#[specta::specta]
pub async fn deactivate_license(
    svc: tauri::State<'_, Arc<Service>>,
) -> Result<LicenseView, String> {
    svc.deactivate(Utc::now()).await.map(view).map_err(err)
}

/// Open the turtlebox.studio page in the browser: `buy` or `manage`. Only these two
/// fixed addresses can be opened. In the Mac App Store version `buy` starts the App Store purchase
/// and `restore` asks the App Store for an earlier one.
#[tauri::command]
#[specta::specta]
pub fn open_license_page(app: tauri::AppHandle, which: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    if cfg!(feature = "mas") {
        return match which.as_str() {
            "buy" => crate::store::buy(),
            "restore" => crate::store::restore(),
            _ => Err("unknown page".into()),
        };
    }
    let url = match which.as_str() {
        "buy" => api::PURCHASE_URL,
        "manage" => api::MY_LICENSE_URL,
        _ => return Err("unknown page".into()),
    };
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

/// Open one of CeeVee's public pages in the browser: `privacy`, `terms` or `help`. Only these
/// fixed addresses can be opened.
#[tauri::command]
#[specta::specta]
pub fn open_info_page(app: tauri::AppHandle, which: String) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let url = match which.as_str() {
        "privacy" => api::PRIVACY_URL,
        "terms" => api::TERMS_URL,
        "help" => api::HELP_URL,
        _ => return Err("unknown page".into()),
    };
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|e| e.to_string())
}

/// Refuse a write while the app is read-only (trial over, no license).
pub async fn require_write(svc: &Service) -> Result<(), String> {
    svc.require_write(Utc::now()).await.map_err(err)
}

/// License type and trial day for the anonymous usage statistics: never the key, email or seats.
pub async fn usage_license(app: &tauri::AppHandle) -> (&'static str, Option<i64>) {
    let Some(svc) = app.try_state::<Arc<Service>>() else {
        return ("none", None);
    };
    let Ok(r) = svc.status(Utc::now()).await else {
        return ("none", None);
    };
    match r.status {
        Status::Licensed { .. } => ("paid", None),
        Status::Expired { .. } => ("expired", None),
        Status::Trial { days_left, .. } => ("trial", Some((14 - i64::from(days_left)).max(0))),
        Status::NotStarted => ("trial", Some(0)),
    }
}
