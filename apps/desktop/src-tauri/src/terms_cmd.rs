//! Which version of the license terms the person accepted.
//!
//! It lives in the database in the data folder, which survives app updates. The webview's own
//! storage does not always (a new build can open with an empty one), and that made the setup wizard
//! ask for the terms again after an update.

use ceevee_db::Db;

const KEY: &str = "terms_accepted_version";

/// The terms version the person accepted on this computer, if any.
#[tauri::command]
#[specta::specta]
pub async fn terms_accepted_version(db: tauri::State<'_, Db>) -> Result<Option<String>, String> {
    db.get_setting(KEY)
        .await
        .map(|v| v.filter(|s| !s.is_empty()))
        .map_err(|e| e.to_string())
}

/// Remember that the person accepted this version of the terms.
#[tauri::command]
#[specta::specta]
pub async fn accept_terms(db: tauri::State<'_, Db>, version: String) -> Result<(), String> {
    db.set_setting(KEY, &version)
        .await
        .map_err(|e| e.to_string())
}
