//! Anonymous usage statistics for the UI and the daily sender. All rules live in `ceevee-analytics`.
//!
//! Every UI command is counted by name in `lib.rs` (the invoke handler calls [`count`]). Once a day the
//! summary goes to the High Turtle usage service. Development builds count but never send.

use std::sync::{Arc, OnceLock};

use ceevee_analytics::{Analytics, Facts, Notice};
use serde::Serialize;
use specta::Type;
use tauri::Manager;

pub type Handle = Arc<Analytics>;

static HANDLE: OnceLock<Handle> = OnceLock::new();

/// Counts one UI command (called for every command before it runs).
pub fn count(command: &str) {
    if let Some(a) = HANDLE.get() {
        a.command(command);
    }
}

/// Build the service, note an unexpected close last time as an error code, and start the saver and the
/// daily sender.
pub fn setup(app: &tauri::App, db: ceevee_db::Db) {
    let a: Handle = Arc::new(Analytics::new(db.clone()));
    app.manage(a.clone());
    let log_dir = app.path().app_log_dir().ok();
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        a.load().await;
        let _ = HANDLE.set(a.clone());
        if let Some(c) = log_dir.and_then(|d| ceevee_core::crash::latest_unseen(&d)) {
            let key = c.path.display().to_string();
            if db
                .get_setting("analytics_last_crash")
                .await
                .ok()
                .flatten()
                .as_deref()
                != Some(&key)
            {
                let _ = db.set_setting("analytics_last_crash", &key).await;
                a.error("E_CRASH");
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(90)).await;
        let mut tick = 0u32;
        loop {
            a.flush().await;
            if !cfg!(debug_assertions) && tick % 60 == 0 {
                let (license, trial_day) = crate::license_cmd::usage_license(&handle).await;
                let facts = Facts {
                    version: env!("CARGO_PKG_VERSION").to_string(),
                    os: match std::env::consts::OS {
                        "windows" => "windows",
                        "macos" => "macos",
                        _ => "linux",
                    }
                    .into(),
                    arch: match std::env::consts::ARCH {
                        "x86_64" => Some("x64".into()),
                        "aarch64" => Some("arm64".into()),
                        _ => None,
                    },
                    license: license.into(),
                    trial_day,
                };
                a.send_if_due(&facts).await;
            }
            tick = tick.wrapping_add(1);
            tokio::time::sleep(std::time::Duration::from_secs(60)).await;
        }
    });
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct AnalyticsView {
    /// `unset` until the person has accepted the terms in the first-run step, then `granted`.
    pub consent: String,
    /// Always true: every release build sends.
    pub available: bool,
}

#[tauri::command]
#[specta::specta]
pub async fn analytics_status(a: tauri::State<'_, Handle>) -> Result<AnalyticsView, String> {
    let consent = match a.notice().await {
        Notice::Unseen => "unset",
        Notice::Seen => "granted",
    };
    Ok(AnalyticsView {
        consent: consent.into(),
        available: true,
    })
}

/// The person accepted the terms in the first-run step. (`share` is kept for the UI's existing call; it is ignored,
/// because the anonymous statistics are part of the terms and have no off switch.)
#[tauri::command]
#[specta::specta]
pub async fn set_analytics_consent(a: tauri::State<'_, Handle>, share: bool) -> Result<(), String> {
    let _ = share;
    a.notice_seen().await.map_err(|e| e.to_string())
}
