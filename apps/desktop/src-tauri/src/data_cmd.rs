//! Restoring a backup, deleting everything, and opening CeeVee at login. `ceevee_db::pending`
//! does the first two at the next start; the commands here get them ready and restart.

use std::path::{Path, PathBuf};
use std::time::Duration;

use ceevee_db::pending::Done;
use ceevee_db::Db;
use ceevee_mail::secrets::Keychain;
use tauri::{AppHandle, Manager};

use crate::backup_cmd;

fn data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    app.path().app_data_dir().map_err(|e| e.to_string())
}

/// Close the database, so the next start can move its file, and start again.
async fn restart(app: &AppHandle, db: &Db) -> ! {
    let _ = tokio::time::timeout(Duration::from_secs(5), db.close()).await;
    app.restart()
}

/// Ask for a backup file, for one that is not in the list. Null when the person cancels.
#[tauri::command]
#[specta::specta]
pub async fn choose_backup_file(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let dialog = app
        .dialog()
        .file()
        .set_title("Choose a CeeVee backup")
        .add_filter("CeeVee backup", &["db"]);
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_file())
        .await
        .map_err(|e| e.to_string())?;
    picked
        .map(|p| p.into_path().map_err(|e| e.to_string()))
        .transpose()
        .map(|p| p.map(|p| p.to_string_lossy().to_string()))
}

/// Replace everything in CeeVee with what is in a backup, then restart. The backup is checked
/// first, and what is in CeeVee now is backed up so this can be undone.
#[tauri::command]
#[specta::specta]
pub async fn restore_backup(
    app: AppHandle,
    db: tauri::State<'_, Db>,
    path: String,
) -> Result<(), String> {
    let dir = data_dir(&app)?;
    // Staged before the new backup, which can push the oldest one, perhaps this one, out.
    db.stage_restore(&dir, Path::new(&path))
        .await
        .map_err(|e| e.to_string())?;
    if let Err(e) = backup_cmd::take(&app, &db).await {
        db.cancel_pending(&dir).await;
        return Err(format!(
            "Nothing was restored, because CeeVee couldn't back up what you have now: {e}"
        ));
    }
    restart(&app, &db).await
}

/// Sign out of every account and delete everything CeeVee keeps on this computer except the
/// license, then restart. `backups` also deletes the backup files.
#[tauri::command]
#[specta::specta]
pub async fn delete_all_data(
    app: AppHandle,
    db: tauri::State<'_, Db>,
    backups: bool,
) -> Result<(), String> {
    let dir = data_dir(&app)?;
    let files = if backups {
        Some(backup_cmd::files(&app, &db).await?)
    } else {
        None
    };
    db.stage_delete(&dir, files)
        .await
        .map_err(|e| e.to_string())?;
    // Saved sign-ins live in the keychain, outside the data folder.
    crate::mail_cmd::sign_out_everywhere(&db).await;
    crate::jobsite_cmd::sign_out_everywhere(&Keychain);
    restart(&app, &db).await
}

/// Tell the person how a restore or delete went, once CeeVee is open again.
pub fn announce(app: &AppHandle, done: Option<Done>) {
    let body = match done {
        None => return,
        Some(Done::Restored) => "Your backup is restored.".to_string(),
        Some(Done::RestoreFailed(e)) => {
            tracing::warn!(target: "backup", "restore failed: {e}");
            "The backup could not be restored, so CeeVee kept the data you had.".to_string()
        }
        Some(Done::Deleted { left }) if left.is_empty() => {
            "Everything CeeVee kept on this computer is deleted.".to_string()
        }
        Some(Done::Deleted { left }) => {
            let names: Vec<String> = left.iter().map(|p| p.display().to_string()).collect();
            tracing::warn!("could not delete: {}", names.join(", "));
            format!(
                "Your data is deleted, but these were in use and are still there: {}",
                names.join(", ")
            )
        }
    };
    use tauri_plugin_notification::NotificationExt;
    let _ = app
        .notification()
        .builder()
        .title("CeeVee")
        .body(body)
        .show();
}

/// Whether CeeVee opens when the person signs in to this computer.
#[tauri::command]
#[specta::specta]
pub async fn open_at_login(app: AppHandle) -> Result<bool, String> {
    #[cfg(feature = "appstore")]
    {
        let _ = app;
        Ok(false) // No login item in the sandboxed App Store build.
    }
    #[cfg(not(feature = "appstore"))]
    {
        use tauri_plugin_autostart::ManagerExt;
        app.autolaunch().is_enabled().map_err(|e| e.to_string())
    }
}

/// Turn opening at login on or off. Returns how it stands afterwards.
#[tauri::command]
#[specta::specta]
pub async fn set_open_at_login(app: AppHandle, on: bool) -> Result<bool, String> {
    #[cfg(feature = "appstore")]
    {
        let _ = (app, on);
        Ok(false) // No login item in the sandboxed App Store build.
    }
    #[cfg(not(feature = "appstore"))]
    {
        use tauri_plugin_autostart::ManagerExt;
        let auto = app.autolaunch();
        // Turning off what is already off is an error on some systems.
        if auto.is_enabled().map_err(|e| e.to_string())? != on {
            if on { auto.enable() } else { auto.disable() }.map_err(|e| e.to_string())?;
        }
        auto.is_enabled().map_err(|e| e.to_string())
    }
}
