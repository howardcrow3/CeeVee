//! Scheduled database backups: a copy of the whole database, by default every Sunday at 2 AM
//! local time, keeping the 10 newest. The schedule, catch-up and retention come from the shared
//! `turtle-backup` crate (the same one Golden and Backer use); this module stores its settings
//! and status in the `setting` table and supplies the snapshot.
use std::path::{Path, PathBuf};

use chrono::NaiveDateTime;
use turtle_backup::{
    BackupOutcome, BackupOverview, BackupSettings, BackupStatus, Naming, PendingBackup,
};

use crate::Db;

pub use turtle_backup::{cloud_service, Frequency};

pub const SETTINGS_KEY: &str = "backup.settings";
pub const STATUS_KEY: &str = "backup.status";

/// Backup files are `ceevee-backup-YYYY-MM-DD-HHMMSS.db`.
pub fn naming() -> Naming {
    Naming::new("ceevee", "db")
}

/// The default backup folder, inside CeeVee's own data folder.
pub fn default_folder(app_data_dir: &Path) -> PathBuf {
    app_data_dir.join("Backups")
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

impl Db {
    pub async fn backup_settings(&self) -> Result<BackupSettings, String> {
        let raw = self.get_setting(SETTINGS_KEY).await.map_err(err)?;
        Ok(BackupSettings::from_json(raw.as_deref()))
    }

    async fn backup_status(&self, now: NaiveDateTime) -> Result<BackupStatus, String> {
        let raw = self.get_setting(STATUS_KEY).await.map_err(err)?;
        let status = BackupStatus::from_json(raw.as_deref());
        if status.since.is_none() {
            // The first time: start counting now, so the first backup is the next scheduled one.
            let started = status.start(now);
            self.save_backup_status(&started).await?;
            return Ok(started);
        }
        Ok(status)
    }

    async fn save_backup_status(&self, status: &BackupStatus) -> Result<(), String> {
        self.set_setting(STATUS_KEY, &status.to_json())
            .await
            .map_err(err)
    }

    /// Everything the Backups settings page shows.
    pub async fn backup_overview(
        &self,
        default_folder: &Path,
        now: NaiveDateTime,
    ) -> Result<BackupOverview, String> {
        Ok(BackupOverview::build(
            self.backup_settings().await?,
            self.backup_status(now).await?,
            default_folder,
            &naming(),
            now,
        ))
    }

    /// Save new settings. The schedule counts from now, so changing it doesn't set off a backup
    /// for a time that has already passed.
    pub async fn set_backup_settings(
        &self,
        settings: BackupSettings,
        default_folder: &Path,
        now: NaiveDateTime,
    ) -> Result<BackupOverview, String> {
        let settings = settings.validated()?;
        if let Some(folder) = &settings.folder {
            let folder = Path::new(folder);
            if folder.exists() && !folder.is_dir() {
                return Err("That backup location is a file, not a folder.".into());
            }
        }
        self.set_setting(SETTINGS_KEY, &settings.to_json())
            .await
            .map_err(err)?;
        let status = self.backup_status(now).await?.restart(now);
        self.save_backup_status(&status).await?;
        self.backup_overview(default_folder, now).await
    }

    /// Back up now, whatever the schedule says, and record how it went.
    pub async fn back_up_now(
        &self,
        default_folder: &Path,
        now: NaiveDateTime,
    ) -> Result<BackupOverview, String> {
        self.take_backup(default_folder, now).await?;
        self.backup_overview(default_folder, now).await
    }

    /// Run a scheduled backup if one is due, including one missed while the computer was off.
    /// `None` when nothing was due.
    pub async fn run_due_backup(
        &self,
        default_folder: &Path,
        now: NaiveDateTime,
    ) -> Option<Result<BackupOutcome, String>> {
        let settings = self.backup_settings().await.ok()?;
        let status = self.backup_status(now).await.ok()?;
        if !turtle_backup::is_due(&settings, &status, now) {
            return None;
        }
        Some(self.take_backup(default_folder, now).await)
    }

    async fn take_backup(
        &self,
        default_folder: &Path,
        now: NaiveDateTime,
    ) -> Result<BackupOutcome, String> {
        let settings = self.backup_settings().await?;
        let status = self.backup_status(now).await?;
        let folder = settings.folder_or(default_folder);
        let result = match PendingBackup::begin(&folder, &naming(), now) {
            Ok(pending) => {
                let written = self.snapshot_to(pending.temp_path()).await.map_err(err);
                pending.finish(written, settings.keep)
            }
            Err(e) => Err(e),
        };
        let status = match &result {
            Ok(outcome) => status.succeeded(now, outcome),
            Err(e) => status.failed(now, e),
        };
        self.save_backup_status(&status).await?;
        result
    }
}
