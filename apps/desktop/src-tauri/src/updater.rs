//! In-app updates: check the signed manifest and install on request. The
//! public key and endpoint live in `tauri.conf.json`; update files are signed
//! at release time with the private updater key.

use serde::Serialize;
use specta::Type;
use tauri::AppHandle;
use tauri_plugin_updater::UpdaterExt;

#[derive(Debug, Clone, Serialize, Type)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
}

/// Ask the update server whether a newer version exists.
#[tauri::command]
#[specta::specta]
pub async fn check_for_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    let update = match app.updater().map_err(|e| e.to_string())?.check().await {
        Ok(update) => update,
        // The server answered but has no update feed (404, no release yet): up to date.
        Err(tauri_plugin_updater::Error::ReleaseNotFound) => None,
        // No answer at all. Tell "you are offline" apart from "our update server
        // is not up yet" by trying the main site, which is always published.
        Err(tauri_plugin_updater::Error::Reqwest(e)) => {
            tracing::warn!("update check could not reach the server: {e}");
            return Err(if site_reachable().await {
                "No updates are published yet. This build can't check for updates until the first release is out."
            } else {
                "Couldn't reach the update server. Check your internet connection and try again."
            }
            .into());
        }
        Err(e) => return Err(e.to_string()),
    };
    Ok(update.map(|u| UpdateInfo {
        version: u.version.clone(),
        notes: u.body.clone(),
    }))
}

/// True when the main website answers, so a failed update check is not the user's connection.
async fn site_reachable() -> bool {
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
    else {
        return false;
    };
    client
        .head("https://turtlebox.studio/")
        .send()
        .await
        .is_ok()
}

/// Download, verify (signature) and install the newest version, then restart.
#[tauri::command]
#[specta::specta]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let Some(update) = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    app.restart()
}
