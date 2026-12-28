//! Restoring a backup and deleting everything. Both replace the database file, which cannot be
//! done while it is in use, so the app writes down what was asked (`pending.json`), restarts, and
//! this module carries it out before the database is opened.
//!
//! Every step can be repeated, so a crash or power cut part way through is finished at the next
//! start. The license, the trial start and a few settings about this computer are carried over,
//! so restoring an old backup or deleting everything never changes what the person has paid for.

use std::path::{Path, PathBuf};

use ceevee_core::{Error, Result};
use serde::{Deserialize, Serialize};

use crate::{connect, db_err, Db, MIGRATOR};

pub const DB_FILE: &str = "ceevee.db";
const MARKER: &str = "pending.json";
const STAGED: &str = "restore-pending.db";
/// The database a restore replaced, kept next to it until the next restore.
const REPLACED: &str = "ceevee.db.before-restore";
/// Settings about this computer rather than the job search.
const KEEP_SETTINGS: [&str; 3] = [
    crate::backup::SETTINGS_KEY,
    crate::backup::STATUS_KEY,
    "launch_at_login.initialized",
];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
struct License {
    trial_started_at: Option<String>,
    license_blob: Option<String>,
    last_checked_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Action {
    Restore,
    /// Delete everything. `backups` are backup files to delete too.
    Delete {
        keep_backups: bool,
        backups: Vec<PathBuf>,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Pending {
    action: Action,
    license: Option<License>,
    settings: Vec<(String, String)>,
}

/// What was carried out when the database was opened.
#[derive(Debug, Clone, PartialEq)]
pub enum Done {
    Restored,
    /// The backup could not be opened after all, so the data from before is back.
    RestoreFailed(String),
    /// Everything was deleted, except these files that were in use.
    Deleted {
        left: Vec<PathBuf>,
    },
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(suffix);
    path.with_file_name(name)
}

/// Right after a restart the previous copy of the app can hold a file for a moment.
fn retry<T>(mut f: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    for _ in 0..20 {
        match f() {
            Ok(v) => return Ok(v),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(e),
            Err(_) => std::thread::sleep(std::time::Duration::from_millis(150)),
        }
    }
    f()
}

fn remove(path: &Path) -> std::io::Result<()> {
    let gone = retry(|| {
        if path.is_dir() && !path.is_symlink() {
            std::fs::remove_dir_all(path)
        } else {
            std::fs::remove_file(path)
        }
    });
    match gone {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Move a database together with its `-wal` and `-shm` files, replacing what is at `to`.
fn move_db(from: &Path, to: &Path) -> std::io::Result<()> {
    for suffix in ["", "-wal", "-shm"] {
        remove(&with_suffix(to, suffix))?;
    }
    for suffix in ["-wal", "-shm", ""] {
        let part = with_suffix(from, suffix);
        if part.exists() {
            retry(|| std::fs::rename(&part, with_suffix(to, suffix)))?;
        }
    }
    Ok(())
}

/// Undo `move_db(path, replaced)`, also when it stopped part way.
fn put_back(replaced: &Path, path: &Path) -> std::io::Result<()> {
    if replaced.exists() {
        return move_db(replaced, path);
    }
    // The database itself never moved; only its side files may have.
    for suffix in ["-wal", "-shm"] {
        let part = with_suffix(replaced, suffix);
        if part.exists() {
            retry(|| std::fs::rename(&part, with_suffix(path, suffix)))?;
        }
    }
    Ok(())
}

/// Check that `file` is a whole CeeVee database that this version can open. Works on `file` as it
/// is given, so pass a copy: opening a database can write next to it.
async fn check(file: &Path) -> Result<()> {
    let not_ours = || Error::Invalid("That file is not a CeeVee backup.".into());
    let head = std::fs::read(file).map(|b| b.starts_with(b"SQLite format 3\0"))?;
    if !head {
        return Err(not_ours());
    }
    let pool = connect(file.to_string_lossy().as_ref(), 1).await?;
    let result = async {
        let (health,): (String,) = sqlx::query_as("PRAGMA quick_check(1)")
            .fetch_one(&pool)
            .await
            .map_err(|_| Error::Invalid("That backup is damaged.".into()))?;
        if health != "ok" {
            return Err(Error::Invalid("That backup is damaged.".into()));
        }
        let applied: Vec<(i64,)> = sqlx::query_as("SELECT version FROM _sqlx_migrations")
            .fetch_all(&pool)
            .await
            .map_err(|_| not_ours())?;
        sqlx::query("SELECT id FROM license_state LIMIT 1")
            .fetch_optional(&pool)
            .await
            .map_err(|_| not_ours())?;
        if applied
            .iter()
            .any(|(v,)| !MIGRATOR.iter().any(|m| m.version == *v))
        {
            return Err(Error::Invalid(
                "That backup was made by a newer version of CeeVee. Update CeeVee, then restore it."
                    .into(),
            ));
        }
        Ok(())
    }
    .await;
    pool.close().await;
    result
}

impl Db {
    async fn pending(&self, action: Action) -> Result<Pending> {
        let row: Option<(Option<String>, Option<String>, Option<String>)> = sqlx::query_as(
            "SELECT trial_started_at, license_blob, last_checked_at FROM license_state WHERE id = 1",
        )
        .fetch_optional(self.pool())
        .await
        .map_err(db_err)?;
        let mut settings = Vec::new();
        for key in KEEP_SETTINGS {
            if let Some(v) = self.get_setting(key).await? {
                settings.push((key.to_string(), v));
            }
        }
        Ok(Pending {
            action,
            license: row.map(|(t, l, c)| License {
                trial_started_at: t,
                license_blob: l,
                last_checked_at: c,
            }),
            settings,
        })
    }

    /// Get `backup` ready to replace the database at the next start. The file itself is only read.
    pub async fn stage_restore(&self, data_dir: &Path, backup: &Path) -> Result<()> {
        let staged = data_dir.join(STAGED);
        let part = data_dir.join(format!("{STAGED}.part"));
        // The copy an earlier restore kept goes now, so from here on a file by that name can only
        // be the data this restore replaced.
        for old in [&part, &staged, &data_dir.join(REPLACED)] {
            for suffix in ["", "-wal", "-shm"] {
                remove(&with_suffix(old, suffix))?;
            }
        }
        std::fs::copy(backup, &part)
            .map_err(|e| Error::Invalid(format!("Couldn't read that backup: {e}")))?;
        if let Err(e) = check(&part).await {
            for suffix in ["", "-wal", "-shm"] {
                let _ = remove(&with_suffix(&part, suffix));
            }
            return Err(e);
        }
        let pending = self.pending(Action::Restore).await?;
        move_db(&part, &staged)?;
        write_marker(data_dir, &pending)
    }

    /// Forget a restore that has not happened yet.
    pub fn cancel_pending(&self, data_dir: &Path) {
        clear_marker(&data_dir.join(MARKER));
        for suffix in ["", "-wal", "-shm"] {
            let _ = remove(&with_suffix(&data_dir.join(STAGED), suffix));
        }
    }

    /// Get ready to delete everything at the next start. `backups` are backup files to delete
    /// too; `None` keeps every backup.
    pub async fn stage_delete(&self, data_dir: &Path, backups: Option<Vec<PathBuf>>) -> Result<()> {
        let mut pending = self
            .pending(Action::Delete {
                keep_backups: backups.is_none(),
                backups: backups.clone().unwrap_or_default(),
            })
            .await?;
        // The last backup's date and size describe files that are about to go.
        if backups.is_some() {
            pending
                .settings
                .retain(|(k, _)| k != crate::backup::STATUS_KEY);
        }
        write_marker(data_dir, &pending)
    }

    /// Carry out a waiting restore or delete, then open the database in `data_dir`.
    pub async fn open_app(data_dir: &Path) -> Result<(Self, Option<Done>)> {
        let path = data_dir.join(DB_FILE);
        let marker = data_dir.join(MARKER);
        let Some(pending) = std::fs::read(&marker)
            .ok()
            .and_then(|b| serde_json::from_slice::<Pending>(&b).ok())
        else {
            clear_marker(&marker);
            return Ok((Self::open(&path).await?, None));
        };
        let (db, done) = match &pending.action {
            Action::Restore => {
                let staged = data_dir.join(STAGED);
                let replaced = data_dir.join(REPLACED);
                let opened = async {
                    // Already moved if an earlier start got this far.
                    if staged.exists() {
                        if path.exists() {
                            move_db(&path, &replaced)?;
                        }
                        move_db(&staged, &path)?;
                    }
                    let db = Self::open(&path).await?;
                    db.carry_over(&pending).await?;
                    Ok::<_, Error>(db)
                }
                .await;
                match opened {
                    Ok(db) => (db, Done::Restored),
                    Err(e) => {
                        put_back(&replaced, &path)?;
                        let _ = remove(&staged);
                        // The marker goes first, so a second failure cannot repeat this.
                        clear_marker(&marker);
                        (Self::open(&path).await?, Done::RestoreFailed(e.to_string()))
                    }
                }
            }
            Action::Delete {
                keep_backups,
                backups,
            } => {
                let left = delete_all(data_dir, *keep_backups, backups)?;
                let db = Self::open(&path).await?;
                db.carry_over(&pending).await?;
                (db, Done::Deleted { left })
            }
        };
        clear_marker(&marker);
        Ok((db, Some(done)))
    }

    async fn carry_over(&self, pending: &Pending) -> Result<()> {
        sqlx::query("DELETE FROM license_state")
            .execute(self.pool())
            .await
            .map_err(db_err)?;
        if let Some(l) = &pending.license {
            sqlx::query("INSERT INTO license_state (id, trial_started_at, license_blob, last_checked_at) VALUES (1, ?, ?, ?)")
                .bind(&l.trial_started_at)
                .bind(&l.license_blob)
                .bind(&l.last_checked_at)
                .execute(self.pool())
                .await
                .map_err(db_err)?;
        }
        for (k, v) in &pending.settings {
            self.set_setting(k, v).await?;
        }
        Ok(())
    }
}

fn write_marker(data_dir: &Path, pending: &Pending) -> Result<()> {
    let text = serde_json::to_vec(pending).map_err(|e| Error::Other(e.to_string()))?;
    let part = data_dir.join(format!("{MARKER}.part"));
    std::fs::write(&part, text)?;
    std::fs::rename(&part, data_dir.join(MARKER))?;
    Ok(())
}

/// A marker that stayed would delete everything again at the next start, so if the file cannot be
/// removed it is emptied, which makes it mean nothing.
fn clear_marker(marker: &Path) {
    if remove(marker).is_err() {
        let _ = std::fs::write(marker, b"");
    }
}

/// Empty CeeVee's data folder. The database must go; anything else that is in use is reported.
fn delete_all(data_dir: &Path, keep_backups: bool, backups: &[PathBuf]) -> Result<Vec<PathBuf>> {
    for suffix in ["", "-wal", "-shm"] {
        remove(&with_suffix(&data_dir.join(DB_FILE), suffix))?;
    }
    let kept_folder = crate::backup::default_folder(data_dir);
    let mut left = Vec::new();
    for entry in std::fs::read_dir(data_dir)?.flatten() {
        let p = entry.path();
        let keep = p.file_name().is_some_and(|n| n == MARKER) || (keep_backups && p == kept_folder);
        if !keep && remove(&p).is_err() {
            left.push(p);
        }
    }
    for b in backups {
        if remove(b).is_err() {
            left.push(b.clone());
        }
    }
    Ok(left)
}

#[cfg(test)]
mod tests;
