//! Who the person will meet. There is often more than one interviewer. Names come from the
//! employer's emails, and the person can add, correct or remove anyone; their changes are never
//! undone by a later email.

use ceevee_core::{Error, Result};
use ceevee_db::Db;
use serde::Deserialize;
use specta::Type;
use sqlx::Row;

use super::{check::plain, db_err};

const LONGEST: usize = 80;
const MOST: usize = 12;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Person {
    pub id: i64,
    pub name: String,
    pub role: String,
    pub from_email: bool,
}

/// A row as the person has it on the screen. A new one has no id yet.
#[derive(Debug, Clone, Deserialize, Type)]
pub struct Entry {
    pub id: Option<u32>,
    pub name: String,
    pub role: String,
}

/// Everyone on the list, in the order they were added.
pub async fn list(db: &Db, application: i64) -> Result<Vec<Person>> {
    let rows = sqlx::query(
        "SELECT id, name, role, from_email FROM interviewer \
         WHERE application_id = ? AND removed = 0 ORDER BY id",
    )
    .bind(application)
    .fetch_all(db.pool())
    .await
    .map_err(db_err)?;
    Ok(rows
        .iter()
        .map(|r| Person {
            id: r.get("id"),
            name: r.get("name"),
            role: r.get("role"),
            from_email: r.get::<i64, _>("from_email") == 1,
        })
        .collect())
}

/// Add the people an email names. Nobody is added twice, and someone the person removed stays
/// off. For a new round, people an earlier email named make way when this one names others.
pub async fn found(
    db: &Db,
    application: i64,
    named: &[(String, String)],
    new_round: bool,
) -> Result<()> {
    if named.is_empty() {
        return Ok(());
    }
    let mut tx = db.pool().begin().await.map_err(db_err)?;
    let rows = sqlx::query(
        "SELECT id, name, role, from_email, removed FROM interviewer WHERE application_id = ?",
    )
    .bind(application)
    .fetch_all(&mut *tx)
    .await
    .map_err(db_err)?;
    for r in &rows {
        let name = plain(r.get("name"));
        let again = named.iter().find(|(n, _)| plain(n) == name);
        let id: i64 = r.get("id");
        match again {
            Some((_, role)) if r.get::<String, _>("role").is_empty() && !role.is_empty() => {
                sqlx::query("UPDATE interviewer SET role = ? WHERE id = ?")
                    .bind(role)
                    .bind(id)
                    .execute(&mut *tx)
                    .await
                    .map_err(db_err)?;
            }
            None if new_round && r.get::<i64, _>("from_email") == 1 => {
                sqlx::query("DELETE FROM interviewer WHERE id = ? AND removed = 0")
                    .bind(id)
                    .execute(&mut *tx)
                    .await
                    .map_err(db_err)?;
            }
            _ => {}
        }
    }
    let known: Vec<String> = rows.iter().map(|r| plain(r.get("name"))).collect();
    for (name, role) in named {
        if known.contains(&plain(name)) {
            continue;
        }
        sqlx::query(
            "INSERT INTO interviewer (application_id, name, role, from_email) VALUES (?, ?, ?, 1)",
        )
        .bind(application)
        .bind(name)
        .bind(role)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    }
    tx.commit().await.map_err(db_err)
}

/// Keep the list as the person has it. Rows with no name are ignored, so a new row can be typed
/// in peace. Returns the list with an id for each.
pub async fn set(db: &Db, application: i64, entries: &[Entry]) -> Result<Vec<Person>> {
    if entries.len() > MOST {
        return Err(Error::Invalid(format!("List up to {MOST} people.")));
    }
    let tidy = |s: &str| -> String {
        let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
        s.chars().take(LONGEST).collect()
    };
    let mut tx = db.pool().begin().await.map_err(db_err)?;
    let mut kept: Vec<i64> = Vec::new();
    for e in entries {
        let (name, role) = (tidy(&e.name), tidy(&e.role));
        if name.is_empty() {
            continue;
        }
        if let Some(id) = e.id {
            // Once corrected it is the person's own entry, so `from_email` goes. An unchanged one
            // keeps it.
            let done = sqlx::query(
                "UPDATE interviewer SET from_email = from_email AND name = ?1 AND role = ?2, \
                 name = ?1, role = ?2, removed = 0 WHERE id = ?3 AND application_id = ?4",
            )
            .bind(&name)
            .bind(&role)
            .bind(i64::from(id))
            .bind(application)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
            if done.rows_affected() == 1 {
                kept.push(i64::from(id));
                continue;
            }
        }
        let id = sqlx::query_scalar(
            "INSERT INTO interviewer (application_id, name, role) VALUES (?, ?, ?) RETURNING id",
        )
        .bind(application)
        .bind(&name)
        .bind(&role)
        .fetch_one(&mut *tx)
        .await
        .map_err(db_err)?;
        kept.push(id);
    }
    let now = sqlx::query_scalar::<_, i64>(
        "SELECT id FROM interviewer WHERE application_id = ? AND removed = 0",
    )
    .bind(application)
    .fetch_all(&mut *tx)
    .await
    .map_err(db_err)?;
    for id in now.into_iter().filter(|id| !kept.contains(id)) {
        sqlx::query("UPDATE interviewer SET removed = 1 WHERE id = ?")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
    }
    tx.commit().await.map_err(db_err)?;
    list(db, application).await
}
