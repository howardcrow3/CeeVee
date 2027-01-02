//! Postings: ingesting what the sources found, without duplicates.
//!
//! The same job often appears on several boards and at several URLs. A posting counts as a
//! duplicate when its URL is known, or when the same company already has a posting with the same
//! title and location (compared as plain words).

use crate::{companies, db_err, words};
use ceevee_core::{Error, Result};
use ceevee_db::Db;
use serde::{Deserialize, Serialize};
use sqlx::Row;

#[derive(Debug, Clone, Default)]
pub struct NewPosting {
    pub source: String,
    pub url: String,
    pub company: String,
    pub title: String,
    pub location: Option<String>,
    pub level: Option<String>,
    pub pay: Option<String>,
    pub body: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ingest {
    /// A new posting was stored.
    New(i64),
    /// Already known (same URL, or same job from another source); only `last_seen` moved.
    Duplicate(i64),
    /// The company is blocked, so nothing was stored.
    Blocked,
}

/// Store a posting unless it is a duplicate or from a blocked company. `now` is ISO-8601 UTC.
pub async fn ingest(db: &Db, p: &NewPosting, now: &str) -> Result<Ingest> {
    if p.url.trim().is_empty() || p.title.trim().is_empty() {
        return Err(Error::Invalid("a posting needs a URL and a title".into()));
    }
    if let Some(id) = sqlx::query("SELECT id FROM posting WHERE url = ?")
        .bind(&p.url)
        .fetch_optional(db.pool())
        .await
        .map_err(db_err)?
        .map(|r| r.get::<i64, _>("id"))
    {
        touch(db, id, now).await?;
        return Ok(Ingest::Duplicate(id));
    }
    let company = companies::find_or_create(db, &p.company).await?;
    if company.status == companies::Status::Blocked {
        return Ok(Ingest::Blocked);
    }
    let title = words(&p.title);
    let location = words(p.location.as_deref().unwrap_or(""));
    let same = sqlx::query("SELECT id, title, location FROM posting WHERE company_id = ?")
        .bind(company.id)
        .fetch_all(db.pool())
        .await
        .map_err(db_err)?;
    for r in &same {
        let t: String = r.get("title");
        let l: Option<String> = r.get("location");
        if words(&t) == title && words(l.as_deref().unwrap_or("")) == location {
            let id: i64 = r.get("id");
            touch(db, id, now).await?;
            return Ok(Ingest::Duplicate(id));
        }
    }
    let id = sqlx::query(
        "INSERT INTO posting (source, url, company_id, title, location, level, pay, body, first_seen, last_seen) \
         VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
    )
    .bind(&p.source)
    .bind(&p.url)
    .bind(company.id)
    .bind(p.title.trim())
    .bind(&p.location)
    .bind(&p.level)
    .bind(&p.pay)
    .bind(&p.body)
    .bind(now)
    .bind(now)
    .execute(db.pool())
    .await
    .map_err(db_err)?
    .last_insert_rowid();
    Ok(Ingest::New(id))
}

/// Every posting's id and link, newest first. Reads only.
pub async fn links(db: &Db) -> Result<Vec<(i64, String)>> {
    sqlx::query_as("SELECT id, url FROM posting ORDER BY id DESC")
        .fetch_all(db.pool())
        .await
        .map_err(db_err)
}

/// Whether a posting with this exact link is stored. Reads only.
pub async fn url_known(db: &Db, url: &str) -> Result<bool> {
    Ok(sqlx::query("SELECT 1 FROM posting WHERE url = ?")
        .bind(url)
        .fetch_optional(db.pool())
        .await
        .map_err(db_err)?
        .is_some())
}

/// Whether the company already has a posting with this title and place. Reads only.
pub async fn company_has(
    db: &Db,
    company_id: i64,
    title: &str,
    location: Option<&str>,
) -> Result<bool> {
    let (title, location) = (words(title), words(location.unwrap_or("")));
    let rows = sqlx::query("SELECT title, location FROM posting WHERE company_id = ?")
        .bind(company_id)
        .fetch_all(db.pool())
        .await
        .map_err(db_err)?;
    Ok(rows.iter().any(|r| {
        let t: String = r.get("title");
        let l: Option<String> = r.get("location");
        words(&t) == title && words(l.as_deref().unwrap_or("")) == location
    }))
}

async fn touch(db: &Db, id: i64, now: &str) -> Result<()> {
    sqlx::query("UPDATE posting SET last_seen = ? WHERE id = ?")
        .bind(now)
        .bind(id)
        .execute(db.pool())
        .await
        .map_err(db_err)?;
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    New,
    Saved,
    Dismissed,
}

impl State {
    fn as_str(self) -> &'static str {
        match self {
            Self::New => "new",
            Self::Saved => "saved",
            Self::Dismissed => "dismissed",
        }
    }
}

pub async fn set_state(db: &Db, id: i64, state: State) -> Result<()> {
    let n = sqlx::query("UPDATE posting SET state = ? WHERE id = ?")
        .bind(state.as_str())
        .bind(id)
        .execute(db.pool())
        .await
        .map_err(db_err)?
        .rows_affected();
    if n == 0 {
        return Err(Error::NotFound(format!("posting {id}")));
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Posting {
    pub id: i64,
    pub source: String,
    pub url: String,
    pub company_id: Option<i64>,
    pub title: String,
    pub location: Option<String>,
    pub level: Option<String>,
    pub pay: Option<String>,
    pub body: Option<String>,
    pub score: Option<f64>,
    pub first_seen: String,
}

pub async fn get(db: &Db, id: i64) -> Result<Posting> {
    let r = sqlx::query(
        "SELECT id, source, url, company_id, title, location, level, pay, body, score, first_seen \
         FROM posting WHERE id = ?",
    )
    .bind(id)
    .fetch_optional(db.pool())
    .await
    .map_err(db_err)?
    .ok_or_else(|| Error::NotFound(format!("posting {id}")))?;
    Ok(Posting {
        id: r.get("id"),
        source: r.get("source"),
        url: r.get("url"),
        company_id: r.get("company_id"),
        title: r.get("title"),
        location: r.get("location"),
        level: r.get("level"),
        pay: r.get("pay"),
        body: r.get("body"),
        score: r.get("score"),
        first_seen: r.get("first_seen"),
    })
}

/// New (not dismissed) postings for a category, best score first.
pub async fn for_category(db: &Db, category_id: i64, min_score: f64) -> Result<Vec<Posting>> {
    let rows = sqlx::query(
        "SELECT p.id FROM posting p JOIN posting_category pc ON pc.posting_id = p.id \
         WHERE pc.category_id = ? AND pc.score >= ? AND p.state != 'dismissed' \
         ORDER BY pc.score DESC, p.id",
    )
    .bind(category_id)
    .bind(min_score)
    .fetch_all(db.pool())
    .await
    .map_err(db_err)?;
    let mut out = Vec::new();
    for r in rows {
        out.push(get(db, r.get("id")).await?);
    }
    Ok(out)
}

/// One line of the jobs list.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobRow {
    pub id: i64,
    pub title: String,
    pub company: Option<String>,
    pub location: Option<String>,
    pub state: String,
    pub score: Option<f64>,
    pub url: String,
    pub first_seen: String,
    pub company_id: Option<i64>,
    /// Where it was found: `greenhouse` or `lever`.
    pub source: String,
    /// The company is on the watched list.
    pub watching: bool,
    /// You have applied: an application for this job is past the draft stage.
    pub applied: bool,
    /// Pay as the posting states it; `None` when it states none.
    pub pay: Option<crate::pay::PaySummary>,
}

/// Postings you have not dismissed, newest first.
pub async fn recent(db: &Db, limit: i64) -> Result<Vec<JobRow>> {
    let rows = sqlx::query(
        "SELECT p.id, p.title, c.name AS company, p.location, p.state, p.score, p.url, p.first_seen, p.company_id, p.source, p.pay, p.body, (c.status = 'watchlist') AS watching, \
         EXISTS (SELECT 1 FROM application a WHERE a.posting_id = p.id AND a.status != 'draft') AS applied \
         FROM posting p LEFT JOIN company c ON c.id = p.company_id \
         WHERE p.state != 'dismissed' ORDER BY p.first_seen DESC, p.id DESC LIMIT ?",
    )
    .bind(limit)
    .fetch_all(db.pool())
    .await
    .map_err(db_err)?;
    Ok(rows
        .iter()
        .map(|r| JobRow {
            id: r.get("id"),
            title: r.get("title"),
            company: r.get("company"),
            location: r.get("location"),
            state: r.get("state"),
            score: r.get("score"),
            url: r.get("url"),
            first_seen: r.get("first_seen"),
            company_id: r.get("company_id"),
            source: r.get("source"),
            watching: r.get::<Option<bool>, _>("watching").unwrap_or(false),
            applied: r.get::<Option<bool>, _>("applied").unwrap_or(false),
            pay: crate::pay::summarize(
                r.get::<Option<String>, _>("pay").as_deref(),
                r.get::<Option<String>, _>("body").as_deref(),
            ),
        })
        .collect())
}

#[cfg(test)]
mod tests;
