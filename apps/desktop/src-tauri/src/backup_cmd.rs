//! Scheduled database backups (Settings, Backups). The schedule, catch-up and retention live in
//! `ceevee_db::backup` and the shared `turtle-backup` crate; this file is the desktop side: the
//! commands the Backups panel calls, the folder picker, and the background check that runs a
//! due backup shortly after launch (catching up one missed while the computer was off) and then
//! every minute while CeeVee runs (it keeps running in the tray).

use std::path::PathBuf;
use std::time::Duration;

use ceevee_db::backup::{default_folder, Frequency};
use ceevee_db::Db;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::{AppHandle, Manager};
use turtle_backup::{BackupOverview, BackupSettings};

fn now() -> chrono::NaiveDateTime {
    chrono::Local::now().naive_local()
}

/// A local time as `YYYY-MM-DDTHH:MM:SS`.
fn when(t: Option<chrono::NaiveDateTime>) -> Option<String> {
    t.map(|t| t.format("%Y-%m-%dT%H:%M:%S").to_string())
}

fn folder(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(default_folder(&crate::paths::folder(
        app,
        crate::paths::Folder::Data,
    )?))
}

/// What the person chooses. `frequency` is `off`, `daily`, `weekly` or `monthly`; `weekday` 0 is
/// Sunday; a `folder` of null means CeeVee's own Backups folder.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupSettingsView {
    pub frequency: String,
    pub weekday: u8,
    pub day_of_month: u8,
    pub hour: u8,
    pub minute: u8,
    pub folder: Option<String>,
    pub keep: u32,
}

impl From<&BackupSettings> for BackupSettingsView {
    fn from(s: &BackupSettings) -> Self {
        BackupSettingsView {
            frequency: match s.frequency {
                Frequency::Off => "off",
                Frequency::Daily => "daily",
                Frequency::Weekly => "weekly",
                Frequency::Monthly => "monthly",
            }
            .into(),
            weekday: s.weekday,
            day_of_month: s.day_of_month,
            hour: s.hour,
            minute: s.minute,
            folder: s.folder.clone(),
            keep: s.keep,
        }
    }
}

impl TryFrom<BackupSettingsView> for BackupSettings {
    type Error = String;
    fn try_from(v: BackupSettingsView) -> Result<Self, String> {
        Ok(BackupSettings {
            frequency: match v.frequency.as_str() {
                "off" => Frequency::Off,
                "daily" => Frequency::Daily,
                "weekly" => Frequency::Weekly,
                "monthly" => Frequency::Monthly,
                _ => return Err("Pick how often to back up.".into()),
            },
            weekday: v.weekday,
            day_of_month: v.day_of_month,
            hour: v.hour,
            minute: v.minute,
            folder: v.folder,
            keep: v.keep,
        })
    }
}

#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupFileView {
    pub name: String,
    /// Where the file is, for restoring it.
    pub path: String,
    pub taken: String,
    /// Size in bytes (a float so it crosses to TypeScript as a number).
    pub bytes: f64,
}

/// Everything the Backups panel shows. Times are local, `YYYY-MM-DDTHH:MM:SS`.
#[derive(Debug, Clone, Serialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BackupView {
    pub settings: BackupSettingsView,
    pub last_attempt: Option<String>,
    pub last_success: Option<String>,
    pub last_bytes: Option<f64>,
    /// Why the last attempt failed; null when it worked.
    pub last_error: Option<String>,
    pub next_run: Option<String>,
    pub folder: String,
    /// The cloud service syncing the folder, when one does.
    pub cloud_service: Option<String>,
    pub backups: Vec<BackupFileView>,
}

impl From<BackupOverview> for BackupView {
    fn from(o: BackupOverview) -> Self {
        let dir = PathBuf::from(&o.folder);
        BackupView {
            settings: (&o.settings).into(),
            last_attempt: when(o.status.last_attempt),
            last_success: when(o.status.last_success),
            last_bytes: o.status.last_bytes.map(|b| b as f64),
            last_error: o.status.last_error,
            next_run: when(o.next_run),
            folder: o.folder,
            cloud_service: o.cloud_service,
            backups: o
                .backups
                .into_iter()
                .map(|f| BackupFileView {
                    path: dir.join(&f.name).to_string_lossy().to_string(),
                    name: f.name,
                    taken: when(Some(f.taken)).unwrap_or_default(),
                    bytes: f.bytes as f64,
                })
                .collect(),
        }
    }
}

#[tauri::command]
#[specta::specta]
pub async fn backup_status(app: AppHandle, db: tauri::State<'_, Db>) -> Result<BackupView, String> {
    Ok(db.backup_overview(&folder(&app)?, now()).await?.into())
}

/// Save the schedule, folder and how many backups to keep.
#[tauri::command]
#[specta::specta]
pub async fn set_backup_settings(
    app: AppHandle,
    db: tauri::State<'_, Db>,
    settings: BackupSettingsView,
) -> Result<BackupView, String> {
    let settings = BackupSettings::try_from(settings)?;
    Ok(db
        .set_backup_settings(settings, &folder(&app)?, now())
        .await?
        .into())
}

/// Back up now, whatever the schedule says.
#[tauri::command]
#[specta::specta]
pub async fn back_up_now(app: AppHandle, db: tauri::State<'_, Db>) -> Result<BackupView, String> {
    let result = db.back_up_now(&folder(&app)?, now()).await;
    if let Err(e) = &result {
        tracing::warn!(target: "backup", "Back up now failed: {e}");
    }
    Ok(result?.into())
}

/// A backup of everything as it is now, before a restore replaces it.
pub async fn take(app: &AppHandle, db: &Db) -> Result<(), String> {
    db.back_up_now(&folder(app)?, now()).await.map(|_| ())
}

/// Every backup file in the backup folder, wherever that is.
pub async fn files(app: &AppHandle, db: &Db) -> Result<Vec<PathBuf>, String> {
    let o = db.backup_overview(&folder(app)?, now()).await?;
    let dir = PathBuf::from(&o.folder);
    Ok(o.backups.iter().map(|f| dir.join(&f.name)).collect())
}

/// Ask for a backup folder. Null when the person cancels.
#[tauri::command]
#[specta::specta]
pub async fn choose_backup_folder(app: AppHandle) -> Result<Option<String>, String> {
    use tauri_plugin_dialog::DialogExt;
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Choose a folder for CeeVee backups");
    if let Ok(dir) = app.path().document_dir() {
        dialog = dialog.set_directory(dir);
    }
    let picked = tauri::async_runtime::spawn_blocking(move || dialog.blocking_pick_folder())
        .await
        .map_err(|e| e.to_string())?;
    match picked {
        None => Ok(None),
        Some(p) => Ok(Some(
            p.into_path()
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .to_string(),
        )),
    }
}

/// Open the backup folder in Finder or Explorer (made first if no backup has run yet).
#[tauri::command]
#[specta::specta]
pub async fn open_backup_folder(app: AppHandle, db: tauri::State<'_, Db>) -> Result<(), String> {
    let dir = db.backup_settings().await?.folder_or(&folder(&app)?);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't open the backup folder: {e}"))?;
    tauri_plugin_opener::open_path(dir.to_string_lossy().to_string(), None::<&str>)
        .map_err(|e| e.to_string())
}

/// Check for a due backup 30 seconds after launch, then every minute.
pub fn spawn(app: AppHandle, db: Db) {
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(30)).await;
        loop {
            check(&app, &db).await;
            tokio::time::sleep(Duration::from_secs(60)).await;
        }
    });
}

async fn check(app: &AppHandle, db: &Db) {
    let Ok(dir) = folder(app) else { return };
    let was_failing = db
        .backup_overview(&dir, now())
        .await
        .map(|o| o.status.last_error.is_some())
        .unwrap_or(false);
    match db.run_due_backup(&dir, now()).await {
        None => {}
        Some(Ok(out)) => {
            tracing::info!(target: "backup", "scheduled backup saved ({} bytes, {} old removed)", out.bytes, out.removed.len())
        }
        Some(Err(e)) => {
            tracing::warn!(target: "backup", "scheduled backup failed: {e}");
            // Say so once when backups start failing, not on every hourly retry.
            if !was_failing {
                use tauri_plugin_notification::NotificationExt;
                let _ = app
                    .notification()
                    .builder()
                    .title("CeeVee")
                    .body("A scheduled backup didn't work. Open Settings, Backups to see why.")
                    .show();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_cross_the_bridge_both_ways() {
        let s = BackupSettings {
            frequency: Frequency::Monthly,
            day_of_month: 9,
            keep: 4,
            ..Default::default()
        };
        let v = BackupSettingsView::from(&s);
        assert_eq!(v.frequency, "monthly");
        assert_eq!(BackupSettings::try_from(v).unwrap(), s);
        let bad = BackupSettingsView {
            frequency: "hourly".into(),
            ..BackupSettingsView::from(&s)
        };
        assert!(BackupSettings::try_from(bad).is_err());
    }

    #[test]
    fn times_are_local_iso() {
        let t =
            chrono::NaiveDateTime::parse_from_str("2026-12-13 02:00", "%Y-%m-%d %H:%M").unwrap();
        assert_eq!(when(Some(t)).as_deref(), Some("2026-12-13T02:00:00"));
        assert_eq!(when(None), None);
    }
}
