//! Application tracking: the board of applications, their status history and follow-up reminders.
//!
//! Every status change writes a `status_event` row saying who caused it (the user, an email the
//! app read, auto-fill, or the agent), so the history can always be explained.

use ceevee_core::{Error, Result};
use ceevee_db::Db;
use serde::{Deserialize, Serialize};
use sqlx::Row;

fn db_err(e: sqlx::Error) -> Error {
    Error::Database(e.to_string())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Draft,
    Sent,
    Screening,
    Interview,
    Offer,
    Accepted,
    Rejected,
    Declined,
    Withdrawn,
}

impl Status {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Sent => "sent",
            Self::Screening => "screening",
            Self::Interview => "interview",
            Self::Offer => "offer",
            Self::Accepted => "accepted",
            Self::Rejected => "rejected",
            Self::Declined => "declined",
            Self::Withdrawn => "withdrawn",
        }
    }

    pub fn parse(s: &str) -> Result<Self> {
        Ok(match s {
            "draft" => Self::Draft,
            "sent" => Self::Sent,
            "screening" => Self::Screening,
            "interview" => Self::Interview,
            "offer" => Self::Offer,
            "accepted" => Self::Accepted,
            "rejected" => Self::Rejected,
            "declined" => Self::Declined,
            "withdrawn" => Self::Withdrawn,
            other => return Err(Error::Invalid(format!("unknown status {other}"))),
        })
    }

    /// Finished applications no longer need follow-up.
    pub fn is_closed(self) -> bool {
        matches!(
            self,
            Self::Accepted | Self::Rejected | Self::Declined | Self::Withdrawn
        )
    }

    /// Whether moving to `to` makes sense. Moving forward or sideways through the pipeline is
    /// allowed (people skip stages: a recruiter may call before any screening), closing is allowed
    /// from any open stage, and a closed application can only be reopened by an explicit
    /// manual change to `draft` or `sent`... which the UI offers as "undo".
    pub fn can_move_to(self, to: Self) -> bool {
        if self == to {
            return false;
        }
        if self.is_closed() {
            return matches!(to, Self::Draft | Self::Sent);
        }
        if to == Self::Draft {
            return false;
        }
        if to == Self::Accepted {
            return self == Self::Offer;
        }
        true
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    Manual,
    Email,
    Autofill,
    Agent,
}

impl Cause {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Email => "email",
            Self::Autofill => "autofill",
            Self::Agent => "agent",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Application {
    pub id: i64,
    pub posting_id: Option<i64>,
    pub company_id: Option<i64>,
    pub category_id: Option<i64>,
    pub status: Status,
    pub applied_at: Option<String>,
    pub next_interview_at: Option<String>,
    /// A date (`YYYY-MM-DD`) the person has to act by, for example an offer's answer date.
    pub deadline: Option<String>,
    /// A date (`YYYY-MM-DD`) to follow up on.
    pub follow_up_on: Option<String>,
    /// How excited the person is about it, 1 to 5 stars.
    pub excitement: Option<i64>,
    pub board_order: i64,
    pub created_at: String,
}

#[derive(Debug, Clone, Default)]
pub struct NewApplication {
    pub posting_id: Option<i64>,
    pub company_id: Option<i64>,
    pub category_id: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusEvent {
    pub from: Option<Status>,
    pub to: Status,
    pub cause: String,
    pub at: String,
}

const COLUMNS: &str = "id, posting_id, company_id, category_id, status, applied_at, \
                       next_interview_at, deadline, follow_up_on, excitement, board_order, created_at";

fn from_row(r: &sqlx::sqlite::SqliteRow) -> Result<Application> {
    Ok(Application {
        id: r.get("id"),
        posting_id: r.get("posting_id"),
        company_id: r.get("company_id"),
        category_id: r.get("category_id"),
        status: Status::parse(r.get::<String, _>("status").as_str())?,
        applied_at: r.get("applied_at"),
        next_interview_at: r.get("next_interview_at"),
        deadline: r.get("deadline"),
        follow_up_on: r.get("follow_up_on"),
        excitement: r.get("excitement"),
        board_order: r.get("board_order"),
        created_at: r.get("created_at"),
    })
}

/// Create a draft application at the bottom of the draft column. `now` is an ISO-8601 UTC timestamp.
pub async fn create(db: &Db, new: &NewApplication, now: &str) -> Result<Application> {
    let order = next_order(db, Status::Draft).await?;
    let id = sqlx::query(
        "INSERT INTO application (posting_id, company_id, category_id, board_order) \
         VALUES (?, ?, ?, ?)",
    )
    .bind(new.posting_id)
    .bind(new.company_id)
    .bind(new.category_id)
    .bind(order)
    .execute(db.pool())
    .await
    .map_err(db_err)?
    .last_insert_rowid();
    sqlx::query("INSERT INTO status_event (application_id, from_status, to_status, cause, at) VALUES (?, NULL, 'draft', 'manual', ?)")
        .bind(id)
        .bind(now)
        .execute(db.pool())
        .await
        .map_err(db_err)?;
    get(db, id).await
}

async fn next_order(db: &Db, status: Status) -> Result<i64> {
    let row = sqlx::query(
        "SELECT COALESCE(MAX(board_order), -1) + 1 AS n FROM application WHERE status = ?",
    )
    .bind(status.as_str())
    .fetch_one(db.pool())
    .await
    .map_err(db_err)?;
    Ok(row.get("n"))
}

pub async fn get(db: &Db, id: i64) -> Result<Application> {
    let row = sqlx::query(&format!("SELECT {COLUMNS} FROM application WHERE id = ?"))
        .bind(id)
        .fetch_optional(db.pool())
        .await
        .map_err(db_err)?
        .ok_or_else(|| Error::NotFound(format!("application {id}")))?;
    from_row(&row)
}

#[derive(Debug, Clone, Default)]
pub struct Filter {
    pub status: Option<Status>,
    pub category_id: Option<i64>,
    pub company_id: Option<i64>,
}

/// Applications in board order (by column, then position), optionally filtered.
pub async fn list(db: &Db, filter: &Filter) -> Result<Vec<Application>> {
    let rows = sqlx::query(&format!(
        "SELECT {COLUMNS} FROM application \
         WHERE (?1 IS NULL OR status = ?1) AND (?2 IS NULL OR category_id = ?2) \
           AND (?3 IS NULL OR company_id = ?3) AND review <> 'dismissed' \
         ORDER BY board_order, id"
    ))
    .bind(filter.status.map(Status::as_str))
    .bind(filter.category_id)
    .bind(filter.company_id)
    .fetch_all(db.pool())
    .await
    .map_err(db_err)?;
    rows.iter().map(from_row).collect()
}

/// Move an application to a new status and record why. `now` is an ISO-8601 UTC timestamp.
/// Moving to `sent` stamps `applied_at` the first time.
pub async fn set_status(
    db: &Db,
    id: i64,
    to: Status,
    cause: Cause,
    now: &str,
) -> Result<Application> {
    let current = get(db, id).await?;
    if !current.status.can_move_to(to) {
        return Err(Error::Invalid(format!(
            "cannot move an application from {} to {}",
            current.status.as_str(),
            to.as_str()
        )));
    }
    let order = next_order(db, to).await?;
    let mut tx = db.pool().begin().await.map_err(db_err)?;
    sqlx::query(
        "UPDATE application SET status = ?, board_order = ?, \
         applied_at = CASE WHEN ? = 'sent' AND applied_at IS NULL THEN ? ELSE applied_at END \
         WHERE id = ?",
    )
    .bind(to.as_str())
    .bind(order)
    .bind(to.as_str())
    .bind(now)
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    sqlx::query(
        "INSERT INTO status_event (application_id, from_status, to_status, cause, at) \
         VALUES (?, ?, ?, ?, ?)",
    )
    .bind(id)
    .bind(current.status.as_str())
    .bind(to.as_str())
    .bind(cause.as_str())
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    get(db, id).await
}

/// The application's status history, oldest first.
pub async fn history(db: &Db, id: i64) -> Result<Vec<StatusEvent>> {
    let rows = sqlx::query(
        "SELECT from_status, to_status, cause, at FROM status_event \
         WHERE application_id = ? ORDER BY id",
    )
    .bind(id)
    .fetch_all(db.pool())
    .await
    .map_err(db_err)?;
    rows.iter()
        .map(|r| {
            let from: Option<String> = r.get("from_status");
            Ok(StatusEvent {
                from: from.as_deref().map(Status::parse).transpose()?,
                to: Status::parse(r.get::<String, _>("to_status").as_str())?,
                cause: r.get("cause"),
                at: r.get("at"),
            })
        })
        .collect()
}

pub async fn set_next_interview(db: &Db, id: i64, at: Option<&str>) -> Result<()> {
    get(db, id).await?;
    sqlx::query("UPDATE application SET next_interview_at = ? WHERE id = ?")
        .bind(at)
        .bind(id)
        .execute(db.pool())
        .await
        .map_err(db_err)?;
    Ok(())
}

/// Reorder one column. `ids` is the new order of that column's applications; ids that are not in
/// the column are rejected so a stale drag cannot scramble another column.
pub async fn reorder(db: &Db, status: Status, ids: &[i64]) -> Result<()> {
    let mut tx = db.pool().begin().await.map_err(db_err)?;
    for (pos, id) in ids.iter().enumerate() {
        let n = sqlx::query("UPDATE application SET board_order = ? WHERE id = ? AND status = ?")
            .bind(pos as i64)
            .bind(id)
            .bind(status.as_str())
            .execute(&mut *tx)
            .await
            .map_err(db_err)?
            .rows_affected();
        if n == 0 {
            return Err(Error::Invalid(format!(
                "application {id} is not in {}",
                status.as_str()
            )));
        }
    }
    tx.commit().await.map_err(db_err)?;
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reminder {
    pub application_id: i64,
    pub status: Status,
    pub quiet_days: i64,
}

/// Applications that have gone quiet: open, past the draft stage, and with no status change for
/// at least `after_days`. Offers are included since they usually have a deadline. `now` is an
/// ISO-8601 UTC timestamp.
pub async fn reminders(db: &Db, now: &str, after_days: i64) -> Result<Vec<Reminder>> {
    let rows = sqlx::query(
        "SELECT a.id AS id, a.status AS status, \
                CAST(julianday(?1) - julianday(MAX(e.at)) AS INTEGER) AS quiet \
         FROM application a JOIN status_event e ON e.application_id = a.id \
         WHERE a.status IN ('sent','screening','interview','offer') AND a.review <> 'dismissed' \
         GROUP BY a.id HAVING quiet >= ?2 ORDER BY quiet DESC, a.id",
    )
    .bind(now)
    .bind(after_days)
    .fetch_all(db.pool())
    .await
    .map_err(db_err)?;
    rows.iter()
        .map(|r| {
            Ok(Reminder {
                application_id: r.get("id"),
                status: Status::parse(r.get::<String, _>("status").as_str())?,
                quiet_days: r.get("quiet"),
            })
        })
        .collect()
}

/// The planning fields of an application, as the person sets them. A `None` clears the field.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Plan {
    pub deadline: Option<String>,
    pub follow_up_on: Option<String>,
    pub excitement: Option<i64>,
}

/// A date as `YYYY-MM-DD`, or an error that says which field is wrong. An empty string clears it.
pub fn read_date(field: &str, v: Option<&str>) -> Result<Option<String>> {
    let Some(v) = v.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    chrono::NaiveDate::parse_from_str(v, "%Y-%m-%d")
        .map(|d| Some(d.format("%Y-%m-%d").to_string()))
        .map_err(|_| Error::Invalid(format!("{field} must be a date like 2026-12-31")))
}

/// Refuse a plan whose dates are not dates or whose excitement is out of range.
pub fn validate_plan(plan: &Plan) -> Result<()> {
    read_date("the deadline", plan.deadline.as_deref())?;
    read_date("the follow-up date", plan.follow_up_on.as_deref())?;
    if let Some(n) = plan.excitement {
        if !(1..=5).contains(&n) {
            return Err(Error::Invalid(
                "excitement must be from 1 to 5 stars".into(),
            ));
        }
    }
    Ok(())
}

/// Set the deadline, follow-up date and excitement of an application in one go.
pub async fn set_plan(db: &Db, id: i64, plan: &Plan) -> Result<Application> {
    get(db, id).await?;
    let deadline = read_date("the deadline", plan.deadline.as_deref())?;
    let follow_up = read_date("the follow-up date", plan.follow_up_on.as_deref())?;
    if let Some(n) = plan.excitement {
        if !(1..=5).contains(&n) {
            return Err(Error::Invalid(
                "excitement must be from 1 to 5 stars".into(),
            ));
        }
    }
    sqlx::query(
        "UPDATE application SET deadline = ?, follow_up_on = ?, excitement = ? WHERE id = ?",
    )
    .bind(deadline)
    .bind(follow_up)
    .bind(plan.excitement)
    .bind(id)
    .execute(db.pool())
    .await
    .map_err(db_err)?;
    get(db, id).await
}

/// Why an application needs a look today.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DueKind {
    FollowUp,
    Deadline,
}

/// One application with a date that is due.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Due {
    pub application_id: i64,
    pub kind: DueKind,
    /// The date, `YYYY-MM-DD`.
    pub on: String,
    /// Days from today: negative when it is already past.
    pub days: i64,
}

/// Open applications whose follow-up date has come, or whose deadline is within `soon_days`
/// (or already past). Closed applications are left out. Soonest first. `today` is `YYYY-MM-DD`.
pub async fn due(db: &Db, today: &str, soon_days: i64) -> Result<Vec<Due>> {
    let rows = sqlx::query(
        "SELECT id, follow_up_on, deadline, \
                CAST(julianday(follow_up_on) - julianday(?1) AS INTEGER) AS fdays, \
                CAST(julianday(deadline) - julianday(?1) AS INTEGER) AS ddays \
         FROM application \
         WHERE status NOT IN ('accepted','rejected','declined','withdrawn') \
           AND review <> 'dismissed' \
           AND (follow_up_on IS NOT NULL OR deadline IS NOT NULL)",
    )
    .bind(today)
    .fetch_all(db.pool())
    .await
    .map_err(db_err)?;
    let mut out = Vec::new();
    for r in &rows {
        let id: i64 = r.get("id");
        if let Some(on) = r.get::<Option<String>, _>("follow_up_on") {
            let days: i64 = r.get("fdays");
            if days <= 0 {
                out.push(Due {
                    application_id: id,
                    kind: DueKind::FollowUp,
                    on,
                    days,
                });
            }
        }
        if let Some(on) = r.get::<Option<String>, _>("deadline") {
            let days: i64 = r.get("ddays");
            if days <= soon_days {
                out.push(Due {
                    application_id: id,
                    kind: DueKind::Deadline,
                    on,
                    days,
                });
            }
        }
    }
    out.sort_by(|a, b| {
        a.days
            .cmp(&b.days)
            .then(a.application_id.cmp(&b.application_id))
    });
    Ok(out)
}

/// Add an application by hand (a job you applied to somewhere else). Creates the company and a
/// posting for it, then moves it to `status`. `now` is an ISO-8601 UTC timestamp.
pub async fn add_manual(
    db: &Db,
    company: &str,
    title: &str,
    status: Status,
    now: &str,
) -> Result<Application> {
    add_manual_with(db, company, title, status, now, None, None).await
}

/// [`add_manual`] with the posting's real address and place when they are known.
pub async fn add_manual_with(
    db: &Db,
    company: &str,
    title: &str,
    status: Status,
    now: &str,
    url: Option<&str>,
    location: Option<&str>,
) -> Result<Application> {
    let (company, title) = (company.trim(), title.trim());
    if company.is_empty() || title.is_empty() {
        return Err(Error::Invalid(
            "an application needs a company and a job title".into(),
        ));
    }
    let posting = crate::postings::NewPosting {
        source: "manual".into(),
        url: match url.map(str::trim).filter(|u| !u.is_empty()) {
            Some(u) => u.to_string(),
            None => format!("manual:{now}:{company}:{title}"),
        },
        company: company.into(),
        title: title.into(),
        location: location
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_string),
        level: None,
        pay: None,
        body: None,
    };
    let posting_id = match crate::postings::ingest(db, &posting, now).await? {
        crate::postings::Ingest::New(id) | crate::postings::Ingest::Duplicate(id) => id,
        crate::postings::Ingest::Blocked => {
            return Err(Error::Invalid(format!(
                "{company} is on your blocked list; unblock it first"
            )))
        }
    };
    let existing = list(db, &Filter::default())
        .await?
        .into_iter()
        .find(|a| a.posting_id == Some(posting_id));
    let app = match existing {
        Some(a) => a,
        None => {
            let company_id = crate::postings::get(db, posting_id).await?.company_id;
            create(
                db,
                &NewApplication {
                    posting_id: Some(posting_id),
                    company_id,
                    category_id: None,
                },
                now,
            )
            .await?
        }
    };
    if app.status == status {
        return Ok(app);
    }
    set_status(db, app.id, status, Cause::Manual, now).await
}

/// Where an application came from and when it last moved: `(origin, review, last_activity)`.
/// `origin` is `email` for a job CeeVee found in mail, `review` is `pending` until the person
/// keeps it, and `last_activity` is the latest of its creation, status changes and linked emails.
pub async fn provenance(db: &Db, id: i64, created_at: &str) -> (String, String, String) {
    sqlx::query_as(
        "SELECT origin, review, MAX(created_at, \
            COALESCE((SELECT MAX(at) FROM status_event WHERE application_id = application.id), ''), \
            COALESCE((SELECT MAX(received_at) FROM email_message WHERE application_id = application.id), '')) \
         FROM application WHERE id = ?",
    )
    .bind(id)
    .fetch_one(db.pool())
    .await
    .unwrap_or_else(|_| ("manual".into(), "confirmed".into(), created_at.to_string()))
}

/// An email linked to an application, as shown on its detail view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkedEmail {
    pub subject: String,
    /// Sender as `Name <address>`, or whichever part is known.
    pub from: String,
    pub received_at: Option<String>,
    /// CeeVee's one-line summary, when one was made.
    pub summary: Option<String>,
    /// The first part of the message, cut at a word boundary.
    pub excerpt: String,
    /// The whole message, as stored.
    pub body: String,
    /// `in` for mail you received, `out` for mail you sent.
    pub direction: String,
    /// A link that opens the conversation in Gmail, only for Gmail accounts.
    pub open_url: Option<String>,
}

const EXCERPT_CHARS: usize = 600;

/// Emails linked to an application, oldest first, so they read as a conversation.
pub async fn emails(db: &Db, id: i64) -> Result<Vec<LinkedEmail>> {
    let rows = sqlx::query(
        "SELECT m.direction, m.subject, m.from_name, m.from_addr, m.received_at, m.summary, m.body, m.thread_id,                 a.provider, a.address          FROM email_message m JOIN mail_account a ON a.id = m.account_id          WHERE m.application_id = ? ORDER BY m.received_at, m.id",
    )
    .bind(id)
    .fetch_all(db.pool())
    .await
    .map_err(db_err)?;
    Ok(rows
        .iter()
        .map(|r| {
            let name: Option<String> = r.get("from_name");
            let addr: Option<String> = r.get("from_addr");
            let from = match (name.filter(|n| !n.trim().is_empty()), addr) {
                (Some(n), Some(a)) => format!("{n} <{a}>"),
                (Some(n), None) => n,
                (None, Some(a)) => a,
                (None, None) => String::new(),
            };
            let body: String = r.get("body");
            let thread: Option<String> = r.get("thread_id");
            let provider: String = r.get("provider");
            let address: String = r.get("address");
            let open_url = match (provider.as_str(), thread) {
                ("gmail", Some(t)) if !t.is_empty() => Some(format!(
                    "https://mail.google.com/mail/?authuser={}#all/{t}",
                    address.replace('@', "%40")
                )),
                _ => None,
            };
            LinkedEmail {
                subject: r.get("subject"),
                from,
                received_at: r.get("received_at"),
                summary: r.get("summary"),
                excerpt: excerpt(&body),
                direction: r.get("direction"),
                body,
                open_url,
            }
        })
        .collect())
}

fn excerpt(body: &str) -> String {
    let flat = body.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= EXCERPT_CHARS {
        return flat;
    }
    let cut: String = flat.chars().take(EXCERPT_CHARS).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a);
    format!("{cut}…")
}

/// Rename the job an application is for.
pub async fn set_title(db: &Db, id: i64, title: &str) -> Result<()> {
    let n = sqlx::query(
        "UPDATE posting SET title = ? WHERE id = (SELECT posting_id FROM application WHERE id = ?)",
    )
    .bind(title)
    .bind(id)
    .execute(db.pool())
    .await
    .map_err(db_err)?
    .rows_affected();
    if n == 0 {
        return Err(Error::NotFound(format!("job for application {id}")));
    }
    Ok(())
}

#[cfg(test)]
mod tests;
