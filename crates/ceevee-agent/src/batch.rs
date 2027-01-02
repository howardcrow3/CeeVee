//! Sending many applications with one approval.
//!
//! Each job moves through the same steps: CeeVee reads its form (`queued`, `checking`), the person
//! reads what would be sent (`review`) and approves it (`approved`), and CeeVee sends it (`sending`,
//! `sent`). Anything it cannot finish goes to `needs_you` or `failed` with the reason.
//!
//! The rules kept here, apart from the browser so that they are tested without one:
//! - Nothing is sent that the person did not approve, and nothing can change after they did.
//! - An application that may have reached the employer is never sent again. If CeeVee stops while
//!   sending, the person is asked to look.
//! - At most so many a day, and not the same company again too soon.
//! - The person can pause at any time; the one being sent finishes, and no other starts.

use ceevee_core::{Error, Result};
use ceevee_db::Db;
use serde::{Deserialize, Serialize};
use sqlx::Row;

const PAUSED: &str = "batch.paused";
const PER_DAY: &str = "batch.per_day";
const COMPANY_DAYS: &str = "batch.company_days";
/// How many times a form that did not open is tried before the person is told.
const TRIES: i64 = 3;

fn db_err(e: sqlx::Error) -> Error {
    Error::Database(e.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Queued,
    Checking,
    Review,
    Approved,
    Sending,
    Sent,
    NeedsYou,
    Failed,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Queued => "queued",
            Self::Checking => "checking",
            Self::Review => "review",
            Self::Approved => "approved",
            Self::Sending => "sending",
            Self::Sent => "sent",
            Self::NeedsYou => "needs_you",
            Self::Failed => "failed",
        }
    }

    fn parse(s: &str) -> Result<Self> {
        Ok(match s {
            "queued" => Self::Queued,
            "checking" => Self::Checking,
            "review" => Self::Review,
            "approved" => Self::Approved,
            "sending" => Self::Sending,
            "sent" => Self::Sent,
            "needs_you" => Self::NeedsYou,
            "failed" => Self::Failed,
            _ => return Err(Error::Database(format!("unknown batch state {s}"))),
        })
    }
}

/// Who wrote an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Author {
    /// From the profile or an answer the person saved.
    Saved,
    /// Drafted by CeeVee.
    Drafted,
    Person,
}

/// One question on the form, with the answer that would be given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    /// The question as the form words it.
    pub label: String,
    pub required: bool,
    /// The choices, when the form only takes one of them.
    #[serde(default)]
    pub options: Vec<String>,
    /// More than one choice can be picked; the answer has one a line.
    #[serde(default)]
    pub several: bool,
    /// It asks the person to agree to something, so only they can answer it.
    #[serde(default)]
    pub agreement: bool,
    /// Empty when there is no answer yet.
    pub answer: String,
    /// Things a drafted answer says that the profile does not, to check before approving.
    #[serde(default)]
    pub unsupported: Vec<String>,
    pub author: Author,
}

impl Question {
    /// Still needs the person before this can be sent.
    pub fn open(&self) -> bool {
        self.required && self.answer.trim().is_empty()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub id: i64,
    pub posting_id: i64,
    pub state: State,
    pub questions: Vec<Question>,
    pub note: Option<String>,
    pub resume_version_id: Option<i64>,
    pub cover_letter_version_id: Option<i64>,
    pub tries: i64,
    pub approved_at: Option<String>,
    pub attempted_at: Option<String>,
}

fn from_row(r: &sqlx::sqlite::SqliteRow) -> Result<Item> {
    let questions: String = r.get("questions");
    Ok(Item {
        id: r.get("id"),
        posting_id: r.get("posting_id"),
        state: State::parse(r.get("state"))?,
        questions: serde_json::from_str(&questions)
            .map_err(|e| Error::Database(format!("batch questions: {e}")))?,
        note: r.get("note"),
        resume_version_id: r.get("resume_version_id"),
        cover_letter_version_id: r.get("cover_letter_version_id"),
        tries: r.get("tries"),
        approved_at: r.get("approved_at"),
        attempted_at: r.get("attempted_at"),
    })
}

pub async fn list(db: &Db) -> Result<Vec<Item>> {
    let rows = sqlx::query("SELECT * FROM batch_item ORDER BY id")
        .fetch_all(db.pool())
        .await
        .map_err(db_err)?;
    rows.iter().map(from_row).collect()
}

pub async fn get(db: &Db, id: i64) -> Result<Item> {
    let row = sqlx::query("SELECT * FROM batch_item WHERE id = ?")
        .bind(id)
        .fetch_optional(db.pool())
        .await
        .map_err(db_err)?
        .ok_or_else(|| Error::NotFound(format!("batch item {id}")))?;
    from_row(&row)
}

/// A job that was not added, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotAdded {
    pub posting_id: i64,
    pub why: &'static str,
}

/// Put jobs in the batch. A job already applied to, under this or another link, is left out.
pub async fn add(db: &Db, postings: &[i64], now: &str) -> Result<Vec<NotAdded>> {
    let mut left_out = Vec::new();
    for &id in postings {
        if let Some(why) = refuse(db, id).await? {
            left_out.push(NotAdded {
                posting_id: id,
                why,
            });
            continue;
        }
        // One that stopped before anything was sent may be tried again from the start.
        sqlx::query(
            "INSERT INTO batch_item (posting_id, added_at) VALUES (?1, ?2) \
             ON CONFLICT(posting_id) DO UPDATE SET state = 'queued', questions = '[]', \
             note = NULL, tries = 0, approved_at = NULL, added_at = ?2 \
             WHERE state IN ('needs_you','failed') AND attempted_at IS NULL",
        )
        .bind(id)
        .bind(now)
        .execute(db.pool())
        .await
        .map_err(db_err)?;
    }
    Ok(left_out)
}

async fn refuse(db: &Db, posting_id: i64) -> Result<Option<&'static str>> {
    let posting = sqlx::query(
        "SELECT p.company_id, p.title, c.status AS company FROM posting p \
         LEFT JOIN company c ON c.id = p.company_id WHERE p.id = ?",
    )
    .bind(posting_id)
    .fetch_optional(db.pool())
    .await
    .map_err(db_err)?
    .ok_or_else(|| Error::NotFound(format!("posting {posting_id}")))?;
    if posting.get::<Option<String>, _>("company").as_deref() == Some("blocked") {
        return Ok(Some("you blocked this company"));
    }
    // The same job is often listed under more than one link.
    let same = "(SELECT id FROM posting WHERE id = ?1 OR (company_id = ?2 AND \
                lower(trim(title)) = lower(trim(?3))))";
    let company: Option<i64> = posting.get("company_id");
    let title: String = posting.get("title");
    let applied: i64 = sqlx::query_scalar(&format!(
        "SELECT COUNT(*) FROM application WHERE status <> 'draft' AND posting_id IN {same}"
    ))
    .bind(posting_id)
    .bind(company)
    .bind(&title)
    .fetch_one(db.pool())
    .await
    .map_err(db_err)?;
    if applied > 0 {
        return Ok(Some("you already applied for this job"));
    }
    let row = sqlx::query(&format!(
        "SELECT posting_id, attempted_at, state FROM batch_item WHERE posting_id IN {same} \
         AND NOT (state IN ('needs_you','failed') AND attempted_at IS NULL)"
    ))
    .bind(posting_id)
    .bind(company)
    .bind(&title)
    .fetch_optional(db.pool())
    .await
    .map_err(db_err)?;
    Ok(row.map(|r| {
        if r.get::<Option<String>, _>("attempted_at").is_some() {
            "CeeVee already sent this one, or started to"
        } else {
            "it is already in the list"
        }
    }))
}

/// Take a job out. One being sent stays until it is done.
pub async fn remove(db: &Db, id: i64) -> Result<()> {
    let gone = sqlx::query("DELETE FROM batch_item WHERE id = ? AND attempted_at IS NULL")
        .bind(id)
        .execute(db.pool())
        .await
        .map_err(db_err)?
        .rows_affected();
    if gone == 0 {
        get(db, id).await?;
        return Err(Error::Invalid(
            "This one was already sent, or is being sent now.".into(),
        ));
    }
    Ok(())
}

/// The next form to read, now marked as being read.
pub async fn next_to_check(db: &Db) -> Result<Option<Item>> {
    let row = sqlx::query(
        "UPDATE batch_item SET state = 'checking', tries = tries + 1 WHERE id = \
         (SELECT id FROM batch_item WHERE state = 'queued' ORDER BY id LIMIT 1) RETURNING *",
    )
    .fetch_optional(db.pool())
    .await
    .map_err(db_err)?;
    row.as_ref().map(from_row).transpose()
}

/// What reading a form found.
#[derive(Debug, Clone, Default)]
pub struct Checked {
    pub questions: Vec<Question>,
    pub note: Option<String>,
    pub resume_version_id: Option<i64>,
    pub cover_letter_version_id: Option<i64>,
}

/// The form was read; the person can look at it now.
pub async fn checked(db: &Db, id: i64, c: &Checked) -> Result<()> {
    let questions = serde_json::to_string(&c.questions).map_err(|e| Error::Other(e.to_string()))?;
    let n = sqlx::query(
        "UPDATE batch_item SET state = 'review', questions = ?, note = ?, resume_version_id = ?, \
         cover_letter_version_id = ? WHERE id = ? AND state = 'checking'",
    )
    .bind(questions)
    .bind(&c.note)
    .bind(c.resume_version_id)
    .bind(c.cover_letter_version_id)
    .bind(id)
    .execute(db.pool())
    .await
    .map_err(db_err)?
    .rows_affected();
    moved(db, id, n).await
}

/// Reading the form did not work. It is tried again a few times, then handed to the person.
pub async fn check_failed(db: &Db, id: i64, why: &str, again: bool) -> Result<()> {
    let n = sqlx::query(
        "UPDATE batch_item SET note = ?1, state = CASE WHEN ?2 AND tries < ?3 THEN 'queued' \
         WHEN ?2 THEN 'failed' ELSE 'needs_you' END WHERE id = ?4 AND state = 'checking'",
    )
    .bind(why)
    .bind(again)
    .bind(TRIES)
    .bind(id)
    .execute(db.pool())
    .await
    .map_err(db_err)?
    .rows_affected();
    moved(db, id, n).await
}

async fn moved(db: &Db, id: i64, changed: u64) -> Result<()> {
    if changed == 0 {
        let now = get(db, id).await?.state.as_str();
        return Err(Error::Invalid(format!("this application is now {now}")));
    }
    Ok(())
}

/// The person's own answer to question `at`. Changing one takes back an approval.
pub async fn set_answer(db: &Db, id: i64, at: usize, answer: &str) -> Result<Item> {
    let mut item = get(db, id).await?;
    if !matches!(item.state, State::Review | State::Approved) {
        return Err(Error::Invalid(
            "This application can't be changed now.".into(),
        ));
    }
    let q = item
        .questions
        .get_mut(at)
        .ok_or_else(|| Error::Invalid("There is no such question.".into()))?;
    let answer = answer.trim();
    let picked: Vec<&str> = if q.several {
        answer.lines().collect()
    } else {
        vec![answer]
    };
    let wrong = picked.iter().find(|p| !q.options.iter().any(|o| o == *p));
    if let Some(wrong) = wrong.filter(|_| !answer.is_empty() && !q.options.is_empty()) {
        return Err(Error::Invalid(format!(
            "\"{wrong}\" is not one of the choices for \"{}\".",
            q.label
        )));
    }
    q.answer = answer.to_string();
    q.author = Author::Person;
    q.unsupported = Vec::new();
    let questions =
        serde_json::to_string(&item.questions).map_err(|e| Error::Other(e.to_string()))?;
    let n = sqlx::query(
        "UPDATE batch_item SET questions = ?, state = 'review', approved_at = NULL \
         WHERE id = ? AND state IN ('review','approved')",
    )
    .bind(questions)
    .bind(id)
    .execute(db.pool())
    .await
    .map_err(db_err)?
    .rows_affected();
    moved(db, id, n).await?;
    get(db, id).await
}

/// The person approves these. Refuses all of them if one is not ready, so that what they approved is
/// what they saw.
pub async fn approve(db: &Db, ids: &[i64], now: &str) -> Result<()> {
    let mut tx = db.pool().begin().await.map_err(db_err)?;
    for id in ids {
        let row = sqlx::query("SELECT * FROM batch_item WHERE id = ? AND state = 'review'")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await
            .map_err(db_err)?
            .ok_or_else(|| Error::Invalid("One of these is no longer ready to send.".into()))?;
        let item = from_row(&row)?;
        if let Some(q) = item.questions.iter().find(|q| q.open()) {
            return Err(Error::Invalid(format!("Answer \"{}\" first.", q.label)));
        }
        sqlx::query("UPDATE batch_item SET state = 'approved', approved_at = ? WHERE id = ?")
            .bind(now)
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(db_err)?;
    }
    tx.commit().await.map_err(db_err)
}

/// The documents or the note about them changed while the person was looking, because they edited one.
pub async fn set_documents(
    db: &Db,
    id: i64,
    resume: Option<i64>,
    cover_letter: Option<i64>,
    note: Option<&str>,
) -> Result<()> {
    let n = sqlx::query(
        "UPDATE batch_item SET resume_version_id = ?, cover_letter_version_id = ?, note = ? \
         WHERE id = ? AND state = 'review'",
    )
    .bind(resume)
    .bind(cover_letter)
    .bind(note)
    .bind(id)
    .execute(db.pool())
    .await
    .map_err(db_err)?
    .rows_affected();
    moved(db, id, n).await
}

/// Start one that stopped again from the beginning, so the person sees and approves it again. For one
/// that may have been sent, call this only when the person says it did not go through.
pub async fn retry(db: &Db, id: i64, now: &str) -> Result<()> {
    let item = get(db, id).await?;
    let applied: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM application WHERE status <> 'draft' AND posting_id = ?",
    )
    .bind(item.posting_id)
    .fetch_one(db.pool())
    .await
    .map_err(db_err)?;
    if applied > 0 {
        return Err(Error::Invalid("You already applied for this job.".into()));
    }
    let n = sqlx::query(
        "UPDATE batch_item SET state = 'queued', questions = '[]', note = NULL, tries = 0, \
         approved_at = NULL, attempted_at = NULL, added_at = ? \
         WHERE id = ? AND state IN ('needs_you','failed')",
    )
    .bind(now)
    .bind(id)
    .execute(db.pool())
    .await
    .map_err(db_err)?
    .rows_affected();
    moved(db, id, n).await
}

/// The person says this one was sent: they finished it by hand, or the employer confirmed it.
pub async fn mark_sent(db: &Db, id: i64, now: &str) -> Result<()> {
    let n = sqlx::query(
        "UPDATE batch_item SET state = 'sent', note = NULL, \
         attempted_at = COALESCE(attempted_at, ?) WHERE id = ? AND state IN ('needs_you','failed')",
    )
    .bind(now)
    .bind(id)
    .execute(db.pool())
    .await
    .map_err(db_err)?
    .rows_affected();
    moved(db, id, n).await
}

/// How much may be sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    pub per_day: i64,
    /// Days before another application to the same company.
    pub company_days: i64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            per_day: 10,
            company_days: 30,
        }
    }
}

pub async fn limits(db: &Db) -> Result<Limits> {
    let d = Limits::default();
    let read = |v: Option<String>, or: i64| v.and_then(|v| v.parse().ok()).unwrap_or(or);
    Ok(Limits {
        per_day: read(db.get_setting(PER_DAY).await?, d.per_day),
        company_days: read(db.get_setting(COMPANY_DAYS).await?, d.company_days),
    })
}

pub async fn set_limits(db: &Db, l: Limits) -> Result<()> {
    if !(1..=50).contains(&l.per_day) || !(0..=365).contains(&l.company_days) {
        return Err(Error::Invalid(
            "Choose 1 to 50 applications a day, and 0 to 365 days between applications to a company."
                .into(),
        ));
    }
    db.set_setting(PER_DAY, &l.per_day.to_string()).await?;
    db.set_setting(COMPANY_DAYS, &l.company_days.to_string())
        .await
}

pub async fn paused(db: &Db) -> Result<bool> {
    Ok(db.get_setting(PAUSED).await?.as_deref() == Some("yes"))
}

pub async fn set_paused(db: &Db, on: bool) -> Result<()> {
    db.set_setting(PAUSED, if on { "yes" } else { "no" }).await
}

/// What to do next.
#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    /// Send this one. It is marked as being sent.
    Send(Box<Item>),
    Paused,
    /// The day's number is reached.
    DayFull,
    /// The ones left wait because their company was applied to not long ago.
    CompanyWait,
    Nothing,
}

/// The next approved application, now marked as being sent.
pub async fn next_to_send(db: &Db, now: &str) -> Result<Next> {
    if paused(db).await? {
        return Ok(Next::Paused);
    }
    // The person may have applied by hand after approving.
    sqlx::query(
        "UPDATE batch_item SET state = 'needs_you', note = 'You already applied for this job.' \
         WHERE state = 'approved' AND posting_id IN \
         (SELECT posting_id FROM application WHERE status <> 'draft' AND posting_id IS NOT NULL)",
    )
    .execute(db.pool())
    .await
    .map_err(db_err)?;
    let waiting: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM batch_item WHERE state = 'approved'")
            .fetch_one(db.pool())
            .await
            .map_err(db_err)?;
    if waiting == 0 {
        return Ok(Next::Nothing);
    }
    let l = limits(db).await?;
    // An attempt counts even if it did not finish, because the employer may have received it.
    let today: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM batch_item WHERE julianday(attempted_at) > julianday(?) - 1",
    )
    .bind(now)
    .fetch_one(db.pool())
    .await
    .map_err(db_err)?;
    if today >= l.per_day {
        return Ok(Next::DayFull);
    }
    let row = sqlx::query(
        "UPDATE batch_item SET state = 'sending', attempted_at = ?1 WHERE id = ( \
           SELECT b.id FROM batch_item b JOIN posting p ON p.id = b.posting_id \
           WHERE b.state = 'approved' AND NOT EXISTS ( \
             SELECT 1 FROM batch_item o JOIN posting q ON q.id = o.posting_id \
             WHERE o.id <> b.id AND q.company_id = p.company_id \
             AND julianday(o.attempted_at) > julianday(?1) - ?2) \
           AND NOT EXISTS ( \
             SELECT 1 FROM application a WHERE a.company_id = p.company_id \
             AND julianday(a.applied_at) > julianday(?1) - ?2) \
           ORDER BY b.id LIMIT 1) RETURNING *",
    )
    .bind(now)
    .bind(l.company_days)
    .fetch_optional(db.pool())
    .await
    .map_err(db_err)?;
    match row {
        Some(r) => Ok(Next::Send(Box::new(from_row(&r)?))),
        None => Ok(Next::CompanyWait),
    }
}

/// How sending one ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    Sent,
    /// The button was pressed, or may have been, and the site did not confirm.
    Unsure(String),
    /// Stopped before the button. Nothing was sent.
    Stopped(String),
}

pub async fn finished(db: &Db, id: i64, end: &End) -> Result<()> {
    let (state, note, nothing_sent) = match end {
        End::Sent => (State::Sent, None, false),
        End::Unsure(why) => (State::NeedsYou, Some(why), false),
        End::Stopped(why) => (State::NeedsYou, Some(why), true),
    };
    let n = sqlx::query(
        "UPDATE batch_item SET state = ?1, note = ?2, \
         attempted_at = CASE WHEN ?3 THEN NULL ELSE attempted_at END \
         WHERE id = ?4 AND state = 'sending'",
    )
    .bind(state.as_str())
    .bind(note)
    .bind(nothing_sent)
    .bind(id)
    .execute(db.pool())
    .await
    .map_err(db_err)?
    .rows_affected();
    moved(db, id, n).await
}

/// Call when CeeVee starts. A form being read is read again. One being sent may have gone through, so
/// it is never sent again; the person is asked to look.
pub async fn recover(db: &Db) -> Result<()> {
    sqlx::query(
        "UPDATE batch_item SET note = CASE state WHEN 'sending' THEN \
         'CeeVee closed while sending this one. Check with the employer or your email before applying again.' \
         ELSE note END, \
         state = CASE state WHEN 'sending' THEN 'needs_you' ELSE 'queued' END \
         WHERE state IN ('sending','checking')",
    )
    .execute(db.pool())
    .await
    .map_err(db_err)?;
    Ok(())
}

#[cfg(test)]
mod tests;
