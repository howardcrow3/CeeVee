//! Turtle AI cloud for the UI: the AI choice (setup and Settings, AI), the credit meter, and the
//! signed client the model worker uses. All rules live in `ceevee_ai::cloud`.

use std::sync::Arc;
use std::time::Duration;

use ceevee_ai::cloud::{
    AiSettings, CloudClient, CloudConfig, CloudStatus, Engine, Feature, FeatureInfo, Signer,
};
use ceevee_db::Db;
use serde::Serialize;
use specta::Type;
use tauri::Manager;

/// Where "Add Turtle AI" goes. The storefront shows Turtle AI for CeeVee ($4.97 a month or
/// $49.97 a year) to accounts without Golden, and says Golden's Turtle AI already covers CeeVee.
pub const TURTLE_AI_URL: &str = "https://turtlebox.studio/ceevee/turtle-ai?from=app";

/// Signs with the same per-install keychain key "Send feedback" uses.
struct InstallSigner;

impl Signer for InstallSigner {
    fn sign(&self, timestamp: i64, body: &str) -> (String, String) {
        ceevee_license::feedback::sign(&ceevee_license::feedback::install_key(), timestamp, body)
    }
}

/// Make the client and keep its view of the settings, licence and profile fresh.
pub fn setup(app: &tauri::App) {
    let cloud = Arc::new(CloudClient::new(
        ceevee_ai::cloud::BASE_URL,
        Arc::new(InstallSigner),
    ));
    app.manage(cloud);
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        loop {
            refresh(&handle).await;
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
}

fn platform() -> &'static str {
    if cfg!(target_os = "macos") {
        "macos"
    } else if cfg!(windows) {
        "windows"
    } else {
        "linux"
    }
}

/// Read the stored choice, the licence and the profile's phone and location into the client.
/// Cheap, so it runs before every AI command as well as once a minute.
pub async fn refresh(app: &tauri::AppHandle) {
    let (Some(db), Some(cloud)) = (app.try_state::<Db>(), app.try_state::<Arc<CloudClient>>())
    else {
        return;
    };
    let settings = AiSettings::parse(
        db.get_setting(AiSettings::SETTING_KEY)
            .await
            .ok()
            .flatten()
            .as_deref(),
    );
    let licence = match app.try_state::<Arc<crate::license_cmd::Service>>() {
        Some(lic) => lic.activation_token().await.ok().flatten(),
        None => None,
    };
    let basics = ceevee_profile::repo::get_basics(&db).await.ok();
    cloud.set_config(CloudConfig {
        settings,
        licence,
        phone: basics.as_ref().and_then(|b| b.phone.clone()),
        address: basics.and_then(|b| b.location),
        app_version: env!("CARGO_PKG_VERSION").to_string(),
        platform: platform().to_string(),
    });
}

/// The model worker for an AI command, with the client's settings brought up to date first.
pub async fn worker(
    app: &tauri::AppHandle,
    engine: &crate::models::Engine,
) -> Result<ceevee_ai::ModelWorker, String> {
    refresh(app).await;
    crate::models::worker_for(app, engine)
}

/// Everything the AI tab and the setup step show.
#[derive(Debug, Clone, Serialize, Type)]
pub struct AiView {
    pub settings: AiSettings,
    /// The per-feature switches, in display order, with what each sends and costs.
    pub features: Vec<FeatureInfo>,
    pub status: CloudStatus,
    /// A license is activated on this computer (the cloud needs one).
    pub licensed: bool,
}

fn view(cloud: &CloudClient) -> AiView {
    let cfg = cloud.config();
    AiView {
        settings: cfg.settings,
        features: Feature::ALL.iter().map(|f| f.info()).collect(),
        status: cloud.status(),
        licensed: cfg.licence.is_some(),
    }
}

#[tauri::command]
#[specta::specta]
pub async fn ai_settings(
    app: tauri::AppHandle,
    cloud: tauri::State<'_, Arc<CloudClient>>,
) -> Result<AiView, String> {
    refresh(&app).await;
    Ok(view(&cloud))
}

/// Save the AI choice. Setup and Settings both call this, so they always agree. Choosing the cloud
/// needs the consent dialog first.
#[tauri::command]
#[specta::specta]
pub async fn set_ai_settings(
    app: tauri::AppHandle,
    db: tauri::State<'_, Db>,
    cloud: tauri::State<'_, Arc<CloudClient>>,
    settings: AiSettings,
) -> Result<AiView, String> {
    let mut settings = settings;
    if settings.engine == Engine::Cloud && !settings.consented {
        return Err("Turn on Turtle AI cloud from the consent dialog first.".into());
    }
    settings.cloud_features.sort();
    settings.cloud_features.dedup();
    let json = serde_json::to_string(&settings).map_err(|e| e.to_string())?;
    db.set_setting(AiSettings::SETTING_KEY, &json)
        .await
        .map_err(|e| e.to_string())?;
    refresh(&app).await;
    Ok(view(&cloud))
}

/// What the cloud says right now, for the AI tab.
#[derive(Debug, Clone, Serialize, Type)]
pub struct AiCheck {
    /// The service answered its health check.
    pub reachable: bool,
    /// `on`, `paid-only` or `off`; empty when unreachable.
    pub mode: String,
    pub status: CloudStatus,
    /// Why the cloud can't be used now, in one sentence; empty when it can.
    pub problem: String,
}

/// Check the service and, when the cloud is chosen, fetch the plan and credits.
#[tauri::command]
#[specta::specta]
pub async fn ai_check(
    app: tauri::AppHandle,
    cloud: tauri::State<'_, Arc<CloudClient>>,
) -> Result<AiCheck, String> {
    refresh(&app).await;
    let health = cloud.health().await;
    let reachable = health.as_ref().is_some_and(|h| h.ok);
    let mode = health.map(|h| h.mode).unwrap_or_default();
    let cfg = cloud.config();
    let mut problem = String::new();
    if !reachable {
        problem = ceevee_ai::cloud::Fallback::Unreachable.reason(None);
    } else if mode == "off" {
        problem = "Turtle AI cloud is paused for maintenance. CeeVee uses this computer meanwhile."
            .into();
    } else if cfg.settings.engine == Engine::Cloud && cfg.settings.consented {
        if let Err(f) = cloud.refresh_usage().await {
            let st = cloud.status();
            problem = f.reason(
                st.out_until
                    .as_deref()
                    .or(st.credits.as_ref().map(|c| c.resets_at.as_str())),
            );
        }
    }
    Ok(AiCheck {
        reachable,
        mode,
        status: cloud.status(),
        problem,
    })
}

/// Who answered last, for the line under an answer. (Async because it borrows state.)
#[tauri::command]
#[specta::specta]
pub async fn ai_status(cloud: tauri::State<'_, Arc<CloudClient>>) -> Result<CloudStatus, String> {
    Ok(cloud.status())
}

/// Open the Turtle AI page on turtlebox.studio, where the add-on is bought.
#[tauri::command]
#[specta::specta]
pub fn open_turtle_ai_page(app: tauri::AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    app.opener()
        .open_url(TURTLE_AI_URL, None::<&str>)
        .map_err(|e| e.to_string())
}
