use super::*;

struct Dir(PathBuf);
impl Dir {
    fn new(name: &str) -> Self {
        let p = std::env::temp_dir().join(format!("ceevee-pending-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
}
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

async fn open(dir: &Path) -> (Db, Option<Done>) {
    Db::open_app(dir).await.unwrap()
}

async fn license(db: &Db, blob: &str) {
    sqlx::query("INSERT OR REPLACE INTO license_state (id, trial_started_at, license_blob, last_checked_at) VALUES (1, '2026-01-01T00:00:00Z', ?, NULL)")
        .bind(blob)
        .execute(db.pool())
        .await
        .unwrap();
}

async fn blob(db: &Db) -> Option<String> {
    sqlx::query_as::<_, (Option<String>,)>("SELECT license_blob FROM license_state WHERE id = 1")
        .fetch_optional(db.pool())
        .await
        .unwrap()
        .and_then(|r| r.0)
}

#[tokio::test]
async fn a_restore_brings_back_the_data_but_keeps_this_computers_license() {
    let d = Dir::new("restore");
    let (db, done) = open(&d.0).await;
    assert_eq!(done, None);
    db.set_setting("note", "old").await.unwrap();
    license(&db, "old license").await;
    let backup = d.0.join("elsewhere.db");
    db.snapshot_to(&backup).await.unwrap();

    db.set_setting("note", "new").await.unwrap();
    db.set_setting("launch_at_login.initialized", "1")
        .await
        .unwrap();
    license(&db, "paid license").await;
    db.stage_restore(&d.0, &backup).await.unwrap();
    db.close().await;

    let (db, done) = open(&d.0).await;
    assert_eq!(done, Some(Done::Restored));
    assert_eq!(
        db.get_setting("note").await.unwrap().as_deref(),
        Some("old")
    );
    assert_eq!(blob(&db).await.as_deref(), Some("paid license"));
    assert_eq!(
        db.get_setting("launch_at_login.initialized")
            .await
            .unwrap()
            .as_deref(),
        Some("1")
    );
    assert!(backup.exists(), "the backup itself is only read");
    db.set_setting("note", "after").await.unwrap();
    db.close().await;

    // It happens once: the next start leaves the data alone.
    let (db, done) = open(&d.0).await;
    assert_eq!(done, None);
    assert_eq!(
        db.get_setting("note").await.unwrap().as_deref(),
        Some("after")
    );
}

#[tokio::test]
async fn a_restore_cut_off_between_the_two_moves_is_finished_at_the_next_start() {
    let d = Dir::new("cut-off");
    let (db, _) = open(&d.0).await;
    db.set_setting("note", "old").await.unwrap();
    let backup = d.0.join("elsewhere.db");
    db.snapshot_to(&backup).await.unwrap();
    db.set_setting("note", "new").await.unwrap();
    db.stage_restore(&d.0, &backup).await.unwrap();
    db.close().await;
    move_db(&d.0.join(DB_FILE), &d.0.join(REPLACED))
        .await
        .unwrap();

    let (db, done) = open(&d.0).await;
    assert_eq!(done, Some(Done::Restored));
    assert_eq!(
        db.get_setting("note").await.unwrap().as_deref(),
        Some("old")
    );
}

#[tokio::test]
async fn a_restore_that_will_not_open_puts_the_data_back() {
    let d = Dir::new("roll-back");
    let (db, _) = open(&d.0).await;
    db.set_setting("note", "mine").await.unwrap();
    let backup = d.0.join("elsewhere.db");
    db.snapshot_to(&backup).await.unwrap();
    db.stage_restore(&d.0, &backup).await.unwrap();
    db.close().await;
    std::fs::write(d.0.join(STAGED), b"ruined on the way").unwrap();

    let (db, done) = open(&d.0).await;
    assert!(matches!(done, Some(Done::RestoreFailed(_))), "{done:?}");
    assert_eq!(
        db.get_setting("note").await.unwrap().as_deref(),
        Some("mine")
    );
    db.close().await;
    assert_eq!(open(&d.0).await.1, None);
}

#[tokio::test]
async fn a_failed_restore_never_brings_back_what_an_earlier_restore_replaced() {
    let d = Dir::new("twice");
    let (db, _) = open(&d.0).await;
    db.set_setting("note", "first").await.unwrap();
    let backup = d.0.join("elsewhere.db");
    db.snapshot_to(&backup).await.unwrap();
    db.set_setting("note", "second").await.unwrap();
    db.stage_restore(&d.0, &backup).await.unwrap();
    db.close().await;
    let (db, _) = open(&d.0).await;
    db.set_setting("note", "latest").await.unwrap();
    db.stage_restore(&d.0, &backup).await.unwrap();
    assert!(!d.0.join(REPLACED).exists());
    db.close().await;
    std::fs::write(d.0.join(STAGED), b"ruined").unwrap();
    let (db, done) = open(&d.0).await;
    assert!(matches!(done, Some(Done::RestoreFailed(_))));
    assert_eq!(
        db.get_setting("note").await.unwrap().as_deref(),
        Some("latest")
    );
}

#[tokio::test]
async fn files_that_are_not_backups_are_refused_and_nothing_is_staged() {
    let d = Dir::new("refuse");
    let (db, _) = open(&d.0).await;
    let text = d.0.join("notes.db");
    std::fs::write(&text, b"hello").unwrap();
    let e = db.stage_restore(&d.0, &text).await.unwrap_err();
    assert!(e.to_string().contains("not a CeeVee backup"), "{e}");

    // Another program's database.
    let other = d.0.join("other.db");
    let pool = connect(other.to_string_lossy().as_ref(), 1).await.unwrap();
    sqlx::query("CREATE TABLE t (a)")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    let e = db.stage_restore(&d.0, &other).await.unwrap_err();
    assert!(e.to_string().contains("not a CeeVee backup"), "{e}");

    // One from a newer version.
    let newer = d.0.join("newer.db");
    db.snapshot_to(&newer).await.unwrap();
    let pool = connect(newer.to_string_lossy().as_ref(), 1).await.unwrap();
    sqlx::query("INSERT INTO _sqlx_migrations (version, description, success, checksum, execution_time) VALUES (999999, 'later', 1, x'00', 0)")
        .execute(&pool)
        .await
        .unwrap();
    pool.close().await;
    let e = db.stage_restore(&d.0, &newer).await.unwrap_err();
    assert!(e.to_string().contains("newer version"), "{e}");

    assert!(!d.0.join(MARKER).exists());
    assert!(!d.0.join(STAGED).exists());
}

async fn filled(d: &Path) -> (Db, PathBuf) {
    let (db, _) = open(d).await;
    db.set_setting("note", "private").await.unwrap();
    license(&db, "paid license").await;
    std::fs::create_dir_all(d.join("apply").join("7")).unwrap();
    std::fs::write(d.join("apply").join("7").join("resume.pdf"), b"x").unwrap();
    std::fs::write(d.join("ceevee.db.bak-1"), b"x").unwrap();
    let backups = crate::backup::default_folder(d);
    std::fs::create_dir_all(&backups).unwrap();
    let file = backups.join("ceevee-backup-2026-12-01-020000.db");
    db.snapshot_to(&file).await.unwrap();
    (db, file)
}

#[tokio::test]
async fn deleting_everything_leaves_only_the_license() {
    let d = Dir::new("delete");
    let away = Dir::new("delete-away");
    let (db, _) = filled(&d.0).await;
    let outside = away.0.join("ceevee-backup-2026-12-08-020000.db");
    let theirs = away.0.join("holiday.jpg");
    std::fs::write(&outside, b"x").unwrap();
    std::fs::write(&theirs, b"x").unwrap();
    db.stage_delete(&d.0, Some(vec![outside.clone()]))
        .await
        .unwrap();
    db.close().await;

    let (db, done) = open(&d.0).await;
    assert_eq!(done, Some(Done::Deleted { left: vec![] }));
    assert_eq!(db.get_setting("note").await.unwrap(), None);
    assert_eq!(blob(&db).await.as_deref(), Some("paid license"));
    let mut names: Vec<String> = std::fs::read_dir(&d.0)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().to_string())
        .filter(|n| !n.starts_with(DB_FILE))
        .collect();
    names.sort();
    assert!(names.is_empty(), "{names:?}");
    assert!(!d.0.join("ceevee.db.bak-1").exists());
    assert!(!outside.exists());
    assert!(
        theirs.exists(),
        "only backups are deleted outside the folder"
    );

    // New data is safe at the next start.
    db.set_setting("note", "fresh").await.unwrap();
    db.close().await;
    let (db, done) = open(&d.0).await;
    assert_eq!(done, None);
    assert_eq!(
        db.get_setting("note").await.unwrap().as_deref(),
        Some("fresh")
    );
}

#[tokio::test]
async fn deleting_everything_can_keep_the_backups() {
    let d = Dir::new("delete-keep");
    let (db, backup) = filled(&d.0).await;
    db.stage_delete(&d.0, None).await.unwrap();
    db.close().await;
    let (db, _) = open(&d.0).await;
    assert_eq!(db.get_setting("note").await.unwrap(), None);
    assert!(backup.exists());
    assert!(!d.0.join("apply").exists());
}

#[tokio::test]
async fn a_damaged_note_of_what_to_do_does_nothing() {
    let d = Dir::new("damaged");
    let (db, _) = open(&d.0).await;
    db.set_setting("note", "mine").await.unwrap();
    db.close().await;
    std::fs::write(d.0.join(MARKER), b"{\"action\":").unwrap();
    let (db, done) = open(&d.0).await;
    assert_eq!(done, None);
    assert_eq!(
        db.get_setting("note").await.unwrap().as_deref(),
        Some("mine")
    );
    assert!(!d.0.join(MARKER).exists());
}

#[tokio::test]
async fn side_files_that_vanish_or_were_never_there_do_not_stop_a_move() {
    let d = Dir::new("side-files");
    let (from, to) = (d.0.join("a.db"), d.0.join("b.db"));
    std::fs::write(&from, b"a").unwrap();
    std::fs::write(d.0.join("a.db-wal"), b"w").unwrap();
    std::fs::write(d.0.join("b.db-shm"), b"stale").unwrap();
    move_db(&from, &to).await.unwrap();
    assert!(to.exists() && d.0.join("b.db-wal").exists());
    assert!(!from.exists() && !d.0.join("b.db-shm").exists());
    // The database itself must be there.
    assert!(move_db(&from, &d.0.join("c.db")).await.is_err());
}

/// `Pool::close` alone returned with a connection often still open, and that
/// connection then deleted the side files of the new database.
#[tokio::test]
async fn closing_leaves_no_connection_open() {
    for i in 0..15 {
        let d = Dir::new(&format!("close-{i}"));
        let (db, _) = filled(&d.0).await;
        db.stage_delete(&d.0, None).await.unwrap();
        db.close().await;
        assert_eq!(db.pool().size(), 0, "round {i}");
    }
}
