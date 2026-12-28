//! CI runs the real app through a restore and a delete, restarts included, on Windows and macOS
//! (`scripts/data-self-test.mjs`), because a fault there could lose someone's data. Only in
//! debug builds, and it stops unless it is on a CI machine with no CeeVee data on it.

use std::path::{Path, PathBuf};
use std::time::Duration;

use ceevee_db::Db;
use tauri::{AppHandle, Manager};

use crate::{backup_cmd, data_cmd};

/// A file that says which step comes next and, at the end, `ok` or what went wrong.
const ENV: &str = "CEEVEE_DATA_SELF_TEST";

pub fn spawn(app: AppHandle) {
    let Some(file) = std::env::var_os(ENV).map(PathBuf::from) else {
        return;
    };
    tauri::async_runtime::spawn(async move {
        // Let the app finish starting, so its background work is using the database too.
        tokio::time::sleep(Duration::from_secs(5)).await;
        if let Err(e) = step(&app, &file).await {
            let _ = std::fs::write(&file, format!("failed: {e}"));
            app.exit(1);
        }
    });
}

fn expect(ok: bool, what: &str) -> Result<(), String> {
    if ok {
        Ok(())
    } else {
        Err(what.to_string())
    }
}

async fn note(db: &Db) -> Option<String> {
    db.get_setting("self_test").await.ok().flatten()
}

async fn step(app: &AppHandle, file: &Path) -> Result<(), String> {
    let e = |e: std::io::Error| e.to_string();
    let db = app.state::<Db>();
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?;
    let extra = dir.join("apply").join("self-test.txt");
    let step = std::fs::read_to_string(file).map_err(e)?;
    match step.trim() {
        "start" => {
            expect(std::env::var_os("CI").is_some(), "only for CI machines")?;
            // The app makes its database at the first start, so an older one is somebody's.
            let age = std::fs::metadata(dir.join(ceevee_db::pending::DB_FILE))
                .and_then(|m| m.created())
                .map_err(e)?
                .elapsed()
                .unwrap_or_default();
            expect(
                age < Duration::from_secs(60),
                "this computer already has CeeVee data",
            )?;
            db.set_setting("self_test", "old")
                .await
                .map_err(|e| e.to_string())?;
            backup_cmd::take(app, &db).await?;
            db.set_setting("self_test", "new")
                .await
                .map_err(|e| e.to_string())?;
            std::fs::create_dir_all(dir.join("apply")).map_err(e)?;
            std::fs::write(&extra, "x").map_err(e)?;
            let backup = backup_cmd::files(app, &db).await?.remove(0);
            std::fs::write(file, "restored").map_err(e)?;
            data_cmd::restore_backup(app.clone(), app.state(), backup.display().to_string()).await
        }
        "restored" => {
            expect(
                note(&db).await.as_deref() == Some("old"),
                "the backup was not restored",
            )?;
            expect(extra.exists(), "a restore must only touch the database")?;
            expect(
                backup_cmd::files(app, &db).await?.len() == 2,
                "what was there before was not backed up",
            )?;
            std::fs::write(file, "deleted").map_err(e)?;
            data_cmd::delete_all_data(app.clone(), app.state(), true).await
        }
        "deleted" => {
            expect(note(&db).await.is_none(), "the data is still there")?;
            expect(!extra.exists(), "a file is still there")?;
            expect(
                backup_cmd::files(app, &db).await?.is_empty(),
                "the backups are still there",
            )?;
            expect(!dir.join("pending.json").exists(), "it would delete again")?;
            std::fs::write(file, "ok").map_err(e)?;
            app.exit(0);
            Ok(())
        }
        other => Err(format!("unexpected step {other}")),
    }
}
