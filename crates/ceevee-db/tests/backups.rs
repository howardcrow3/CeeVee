//! Scheduled database backups for CeeVee: settings, Back up now, schedule, catch-up, retention.
use ceevee_db::backup::{default_folder, Frequency};
use ceevee_db::Db;
use chrono::NaiveDateTime;
use std::path::Path;
use turtle_backup::BackupSettings;

fn at(s: &str) -> NaiveDateTime {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%d %H:%M").unwrap()
}

fn files(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|r| {
            r.map(|e| e.unwrap().file_name().into_string().unwrap())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

async fn db_with_data(dir: &Path) -> Db {
    let db = Db::open(&dir.join("ceevee.db")).await.unwrap();
    sqlx::query("INSERT INTO company(name) VALUES ('Acme')")
        .execute(db.pool())
        .await
        .unwrap();
    db
}

#[tokio::test]
async fn defaults_are_weekly_sunday_2am_keep_10() {
    let dir = tempfile::tempdir().unwrap();
    let db = db_with_data(dir.path()).await;
    let o = db
        .backup_overview(&default_folder(dir.path()), at("2026-12-09 15:00"))
        .await
        .unwrap();
    assert_eq!(o.settings.frequency, Frequency::Weekly);
    assert_eq!(
        (o.settings.weekday, o.settings.hour, o.settings.keep),
        (0, 2, 10)
    );
    assert_eq!(o.next_run, Some(at("2026-12-13 02:00")));
    assert!(o.backups.is_empty());
}

#[tokio::test]
async fn back_up_now_copies_the_whole_database() {
    let dir = tempfile::tempdir().unwrap();
    let db = db_with_data(dir.path()).await;
    let folder = default_folder(dir.path());
    let o = db
        .back_up_now(&folder, at("2026-12-09 15:00"))
        .await
        .unwrap();
    assert_eq!(files(&folder), ["ceevee-backup-2026-12-09-150000.db"]);
    assert_eq!(o.status.last_success, Some(at("2026-12-09 15:00")));
    assert!(o.status.last_bytes.unwrap() > 0);
    let copy = Db::open(&folder.join("ceevee-backup-2026-12-09-150000.db"))
        .await
        .unwrap();
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM company WHERE name='Acme'")
        .fetch_one(copy.pool())
        .await
        .unwrap();
    assert_eq!(n, 1);
}

#[tokio::test]
async fn the_schedule_runs_when_due_and_catches_up_a_missed_week() {
    let dir = tempfile::tempdir().unwrap();
    let db = db_with_data(dir.path()).await;
    let folder = default_folder(dir.path());
    db.backup_overview(&folder, at("2026-12-09 15:00"))
        .await
        .unwrap();
    assert!(db
        .run_due_backup(&folder, at("2026-12-13 01:59"))
        .await
        .is_none());
    assert!(db
        .run_due_backup(&folder, at("2026-12-13 02:00"))
        .await
        .unwrap()
        .is_ok());
    assert!(db
        .run_due_backup(&folder, at("2026-12-13 02:01"))
        .await
        .is_none());
    // Off all the next Sunday, opened on Tuesday: one catch-up backup.
    assert!(db
        .run_due_backup(&folder, at("2026-12-22 08:30"))
        .await
        .unwrap()
        .is_ok());
    assert!(db
        .run_due_backup(&folder, at("2026-12-22 08:31"))
        .await
        .is_none());
    assert_eq!(files(&folder).len(), 2);
}

#[tokio::test]
async fn settings_save_and_only_the_newest_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    let db = db_with_data(dir.path()).await;
    let chosen = tempfile::tempdir().unwrap();
    let s = BackupSettings {
        frequency: Frequency::Daily,
        folder: Some(chosen.path().to_string_lossy().to_string()),
        keep: 2,
        ..Default::default()
    };
    let o = db
        .set_backup_settings(
            s.clone(),
            &default_folder(dir.path()),
            at("2026-12-01 00:00"),
        )
        .await
        .unwrap();
    assert_eq!(o.settings, s);
    assert_eq!(db.backup_settings().await.unwrap(), s);
    for day in 1..=4 {
        db.back_up_now(
            &default_folder(dir.path()),
            at(&format!("2026-12-0{day} 12:00")),
        )
        .await
        .unwrap();
    }
    assert_eq!(
        files(chosen.path()),
        [
            "ceevee-backup-2026-12-03-120000.db",
            "ceevee-backup-2026-12-04-120000.db"
        ]
    );
    let bad = BackupSettings {
        keep: 0,
        ..Default::default()
    };
    assert!(db
        .set_backup_settings(bad, &default_folder(dir.path()), at("2026-12-05 00:00"))
        .await
        .is_err());
    assert_eq!(db.backup_settings().await.unwrap(), s);
}

#[tokio::test]
async fn a_failure_is_recorded_and_retried_later() {
    let dir = tempfile::tempdir().unwrap();
    let db = db_with_data(dir.path()).await;
    let blocker = dir.path().join("blocked");
    std::fs::write(&blocker, b"x").unwrap();
    let folder = blocker.join("Backups");
    db.backup_overview(&folder, at("2026-12-09 15:00"))
        .await
        .unwrap();
    assert!(db
        .run_due_backup(&folder, at("2026-12-13 02:00"))
        .await
        .unwrap()
        .is_err());
    let o = db
        .backup_overview(&folder, at("2026-12-13 02:10"))
        .await
        .unwrap();
    assert!(o.status.last_error.is_some());
    assert!(db
        .run_due_backup(&folder, at("2026-12-13 02:30"))
        .await
        .is_none());
    assert!(db
        .run_due_backup(&folder, at("2026-12-13 03:00"))
        .await
        .is_some());
}
