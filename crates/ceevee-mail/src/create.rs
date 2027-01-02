//! Start tracking a job that an email revealed: a recruiter's note, an application receipt for a
//! job added nowhere else, an interview invitation or a rejection. The job is created as
//! "pending review" so the user can confirm or dismiss it; nothing is deleted behind their back.

use ceevee_core::{Error, Result};
use ceevee_db::Db;
use ceevee_search::postings::{self, Ingest, NewPosting};
use ceevee_search::tracking::{self, Cause, NewApplication, Status};
use serde::Serialize;
use sqlx::Row;

use crate::label::{clip, Label};
use crate::parse::ParsedMail;

fn db_err(e: impl std::fmt::Display) -> Error {
    Error::Database(e.to_string())
}

/// What a message did to the job list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Created {
    pub application_id: i64,
    /// `true` when this message started the job; `false` when it belongs to one already known.
    pub new: bool,
}

/// Lowercase letters and digits only, for comparing names.
fn key(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

/// Note the sender's domain on the company when the domain plainly belongs to it ("brightpath.com"
/// for Brightpath Health), so the company's next email links without any guessing. A staffing
/// agency's domain does not match the client's name and is left alone.
async fn remember_domain(db: &Db, company_id: i64, company: &str, mail: &ParsedMail) -> Result<()> {
    let Some(domain) = mail.from_domain() else {
        return Ok(());
    };
    let Some(guess) = crate::extract::company_from_domain(&domain) else {
        return Ok(());
    };
    let (g, c) = (key(&guess), key(company));
    if g.len() < 4 || !(c.starts_with(&g) || g.starts_with(&c)) {
        return Ok(());
    }
    let current: String = sqlx::query_scalar("SELECT email_domains FROM company WHERE id = ?")
        .bind(company_id)
        .fetch_one(db.pool())
        .await
        .map_err(db_err)?;
    let mut list: Vec<String> = serde_json::from_str(&current).unwrap_or_default();
    if !list.contains(&domain) {
        list.push(domain);
        sqlx::query("UPDATE company SET email_domains = ? WHERE id = ?")
            .bind(serde_json::to_string(&list).unwrap_or_else(|_| "[]".into()))
            .bind(company_id)
            .execute(db.pool())
            .await
            .map_err(db_err)?;
    }
    Ok(())
}

/// Words that tie a message to a job: a position, an application, a recruiter.
const JOB_WORDS: &[&str] = &[
    "position",
    "job",
    "hiring",
    "recruit",
    "candidate",
    "application",
    "applied",
    "resume",
    "résumé",
    "cv ",
    "salary",
    "compensation",
    "opening",
    "talent",
    "employment",
    "offer letter",
    "headcount",
    "applicant",
];
/// Words that mean the "interview" is for a show, an article or a study, not a job.
const NOT_JOB_WORDS: &[&str] = &[
    "podcast",
    "episode",
    "guest",
    "my show",
    "our show",
    "the show",
    "livestream",
    "webinar",
    "article",
    "documentary",
    "magazine",
    "newsletter",
    "research study",
    "radio",
];

/// An interview or a recruiter-style note only starts a job when the message ties to a job. A
/// podcast host asking to "schedule an interview" has no position, application or recruiter in it.
/// Rejections, offers and receipts say enough about themselves and pass.
pub fn has_job_context(mail: &ParsedMail, kind: crate::label::Kind) -> bool {
    use crate::label::Kind;
    if !matches!(kind, Kind::Interview | Kind::Inquiry | Kind::Assessment) {
        return true;
    }
    let text = format!("{} {}", mail.subject, clip(&mail.body, 3000)).to_ascii_lowercase();
    if JOB_WORDS.iter().any(|w| text.contains(w)) {
        return true;
    }
    // "role" and "career" alone are weak; they count only when nothing says it is not a job.
    (text.contains("role") || text.contains("career"))
        && !NOT_JOB_WORDS.iter().any(|w| text.contains(w))
}

const NOT_JOB_KEY: &str = "mail.not_job_senders";

fn sender_of(mail: &ParsedMail) -> Option<String> {
    mail.from_address
        .as_deref()
        .map(|a| a.trim().to_ascii_lowercase())
        .filter(|a| !a.is_empty())
}

async fn not_job_senders(db: &Db) -> Result<Vec<String>> {
    let v: Option<String> = sqlx::query_scalar("SELECT value FROM setting WHERE key = ?")
        .bind(NOT_JOB_KEY)
        .fetch_optional(db.pool())
        .await
        .map_err(db_err)?;
    Ok(v.and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default())
}

/// The user said mail from this sender is not about a job.
async fn sender_is_not_a_job(db: &Db, mail: &ParsedMail) -> Result<bool> {
    let Some(from) = sender_of(mail) else {
        return Ok(false);
    };
    Ok(not_job_senders(db).await?.contains(&from))
}

/// Is this mail from a headhunter or placement firm? If so, the firm and the person join the
/// Network list as recruiters. They are a person to know, not an employer, so the caller starts
/// no job from a note that names no role (a "we got your resume" receipt).
pub async fn note_recruiter(db: &Db, mail: &ParsedMail, lab: &Label) -> Result<bool> {
    let domain = mail.from_domain();
    // A well-known firm named in the text beats the company a guess pulled from the sender.
    let firm_guess =
        ceevee_network::recruiters::firm_in_text(&format!("{} {}", mail.subject, mail.body))
            .or_else(|| {
                lab.company
                    .as_deref()
                    .map(str::trim)
                    .filter(|c| !c.is_empty())
                    .map(str::to_string)
            })
            .or_else(|| mail.from_name.clone().filter(|n| !n.contains('@')))
            .or_else(|| {
                domain
                    .as_deref()
                    .and_then(crate::extract::company_from_domain)
            });
    if let Some(reason) = ceevee_network::recruiters::classify(
        firm_guess.as_deref(),
        domain.as_deref(),
        None,
        &mail.body,
    ) {
        let person = mail
            .from_name
            .as_deref()
            .filter(|n| firm_guess.as_deref().is_none_or(|f| key(n) != key(f)) && !n.contains('@'));
        ceevee_network::recruiters::record(
            db,
            firm_guess.as_deref(),
            person,
            mail.from_address.as_deref(),
            reason,
        )
        .await?;
        return Ok(true);
    }
    Ok(false)
}

/// Title shown when an email names the company but not the job.
pub const UNKNOWN_TITLE: &str = "Role not stated in email";

/// Create (or find) the job this email is about. Returns `None` when the email is not enough to
/// start a job (no company, a kind that carries no status, a blocked company) or when the user
/// already dismissed this job. The caller links the message to the result.
pub async fn from_mail(
    db: &Db,
    mail: &ParsedMail,
    lab: &Label,
    now: &str,
) -> Result<Option<Created>> {
    let Some(start) = lab.kind.starts_job_as() else {
        return Ok(None);
    };
    if !has_job_context(mail, lab.kind) || sender_is_not_a_job(db, mail).await? {
        return Ok(None);
    }
    let Some(company) = lab
        .company
        .as_deref()
        .map(str::trim)
        .filter(|c| !c.is_empty())
    else {
        return Ok(None);
    };
    let title = lab
        .job_title
        .as_deref()
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .unwrap_or(UNKNOWN_TITLE);
    let posting = NewPosting {
        source: "email".into(),
        // The same company and title always map to the same posting, so a second email about the
        // job finds the first one's record instead of starting another.
        url: format!("email:{}:{}", key(company), key(title)),
        company: company.into(),
        title: title.into(),
        location: lab.location.clone(),
        level: None,
        pay: None,
        body: Some(clip(&mail.body, 4000).to_string()),
    };
    let posting_id = match postings::ingest(db, &posting, now).await? {
        Ingest::New(id) | Ingest::Duplicate(id) => id,
        Ingest::Blocked => return Ok(None),
    };
    let existing: Option<(i64, String)> = sqlx::query_as(
        "SELECT id, review FROM application WHERE posting_id = ? ORDER BY id LIMIT 1",
    )
    .bind(posting_id)
    .fetch_optional(db.pool())
    .await
    .map_err(db_err)?;
    if let Some((id, review)) = existing {
        return Ok((review != "dismissed").then_some(Created {
            application_id: id,
            new: false,
        }));
    }
    sqlx::query("UPDATE posting SET state = 'saved' WHERE id = ? AND state = 'new'")
        .bind(posting_id)
        .execute(db.pool())
        .await
        .map_err(db_err)?;
    let company_id = postings::get(db, posting_id).await?.company_id;
    let app = tracking::create(
        db,
        &NewApplication {
            posting_id: Some(posting_id),
            company_id,
            category_id: None,
        },
        now,
    )
    .await?;
    sqlx::query("UPDATE application SET origin = 'email', review = 'pending' WHERE id = ?")
        .bind(app.id)
        .execute(db.pool())
        .await
        .map_err(db_err)?;
    if start != Status::Draft {
        tracking::set_status(db, app.id, start, Cause::Email, now).await?;
    }
    if let Some(c) = company_id {
        remember_domain(db, c, company, mail).await?;
    }
    // Score the fit against the person's job types at once, so the Fit column is not empty.
    // With no job types there is nothing to score against, and that is fine.
    let _ = ceevee_search::categories::score_posting(db, posting_id).await;
    Ok(Some(Created {
        application_id: app.id,
        new: true,
    }))
}

/// A job CeeVee found in email that is waiting for the user to confirm or dismiss it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Pending {
    pub application_id: i64,
    pub company: String,
    pub title: String,
    pub location: Option<String>,
    pub status: String,
    /// The message that started the job.
    pub message_id: Option<i64>,
    pub subject: Option<String>,
    pub from: Option<String>,
    pub received_at: Option<String>,
    pub summary: Option<String>,
}

/// Jobs found in email and not yet confirmed or dismissed, newest first.
pub async fn pending(db: &Db) -> Result<Vec<Pending>> {
    let rows = sqlx::query(
        "SELECT a.id, a.status, COALESCE(c.name, '') AS company, COALESCE(p.title, '') AS title, \
                p.location, m.id AS message_id, m.subject, \
                COALESCE(m.from_name, m.from_addr) AS sender, m.received_at, m.summary \
         FROM application a \
         LEFT JOIN company c ON c.id = a.company_id \
         LEFT JOIN posting p ON p.id = a.posting_id \
         LEFT JOIN email_message m \
           ON m.id = (SELECT MIN(id) FROM email_message WHERE application_id = a.id) \
         WHERE a.review = 'pending' ORDER BY a.id DESC",
    )
    .fetch_all(db.pool())
    .await
    .map_err(db_err)?;
    Ok(rows
        .iter()
        .map(|r| Pending {
            application_id: r.get("id"),
            company: r.get("company"),
            title: r.get("title"),
            location: r.get("location"),
            status: r.get("status"),
            message_id: r.get("message_id"),
            subject: r.get("subject"),
            from: r.get("sender"),
            received_at: r.get("received_at"),
            summary: r.get("summary"),
        })
        .collect())
}

async fn set_review(db: &Db, id: i64, review: &str) -> Result<()> {
    let n = sqlx::query("UPDATE application SET review = ? WHERE id = ? AND origin = 'email'")
        .bind(review)
        .bind(id)
        .execute(db.pool())
        .await
        .map_err(db_err)?
        .rows_affected();
    if n == 0 {
        return Err(Error::NotFound(format!("job found in email {id}")));
    }
    Ok(())
}

/// Keep a job found in email: it becomes an ordinary application, and its company joins the
/// watchlist so it is followed up. A blocked company stays blocked.
pub async fn confirm(db: &Db, id: i64) -> Result<()> {
    set_review(db, id, "confirmed").await?;
    sqlx::query(
        "UPDATE company SET status = 'watchlist' WHERE status = 'normal' \
         AND id = (SELECT company_id FROM application WHERE id = ?)",
    )
    .bind(id)
    .execute(db.pool())
    .await
    .map_err(db_err)?;
    Ok(())
}

/// Keep every job found in email that still waits for a decision, and return how many were kept.
/// Jobs the person already dismissed are not waiting, so they stay dismissed.
pub async fn confirm_all(db: &Db) -> Result<u32> {
    let mut n = 0;
    for p in pending(db).await? {
        confirm(db, p.application_id).await?;
        n += 1;
    }
    Ok(n)
}

/// Move an application CeeVee made from email to Network: the firm is marked as a recruiting
/// firm, the person who wrote joins Network as a recruiter, and the entry leaves Applications.
/// Mail from them can still start a job when it names a real role. Returns the contact id.
pub async fn move_to_network(db: &Db, id: i64) -> Result<Option<i64>> {
    let row = sqlx::query(
        "SELECT c.name AS company FROM application a \
         LEFT JOIN company c ON c.id = a.company_id WHERE a.id = ? AND a.origin = 'email'",
    )
    .bind(id)
    .fetch_optional(db.pool())
    .await
    .map_err(db_err)?
    .ok_or_else(|| Error::NotFound(format!("job found in email {id}")))?;
    let company: Option<String> = row.get("company");
    let sender = sqlx::query(
        "SELECT from_name, from_addr FROM email_message \
         WHERE application_id = ? AND direction = 'in' ORDER BY id LIMIT 1",
    )
    .bind(id)
    .fetch_optional(db.pool())
    .await
    .map_err(db_err)?;
    let (name, addr) = match &sender {
        Some(r) => (
            r.get::<Option<String>, _>("from_name"),
            r.get::<Option<String>, _>("from_addr"),
        ),
        None => (None, None),
    };
    let firm = company.as_deref().map(str::trim).filter(|c| !c.is_empty());
    let person = name
        .as_deref()
        .filter(|n| firm.is_none_or(|f| key(n) != key(f)) && !n.contains('@'));
    let contact = ceevee_network::recruiters::record(
        db,
        firm,
        person,
        addr.as_deref(),
        ceevee_network::recruiters::Reason::Chosen,
    )
    .await?;
    // Unlike "Not a job", the sender is not blocked: a real role from them can still count.
    set_review(db, id, "dismissed").await?;
    sqlx::query("UPDATE email_message SET application_id = NULL WHERE application_id = ?")
        .bind(id)
        .execute(db.pool())
        .await
        .map_err(db_err)?;
    Ok(contact)
}

/// Tidy entries made before headhunters were spotted: an email-made application that names no
/// role and comes from a search or staffing firm moves to Network. One that names a real role
/// stays in Applications. Returns how many moved.
pub async fn move_search_firm_entries(db: &Db) -> Result<u32> {
    let rows = sqlx::query(
        "SELECT a.id, c.name AS company, m.from_addr, m.body \
         FROM application a \
         JOIN posting p ON p.id = a.posting_id \
         LEFT JOIN company c ON c.id = a.company_id \
         LEFT JOIN email_message m \
           ON m.id = (SELECT MIN(id) FROM email_message WHERE application_id = a.id) \
         WHERE a.origin = 'email' AND a.review != 'dismissed' AND p.title = ?",
    )
    .bind(UNKNOWN_TITLE)
    .fetch_all(db.pool())
    .await
    .map_err(db_err)?;
    let mut moved = 0;
    for r in rows {
        let company: Option<String> = r.get("company");
        let addr: Option<String> = r.get("from_addr");
        let body: Option<String> = r.get("body");
        let domain = addr
            .as_deref()
            .and_then(|a| a.rsplit_once('@'))
            .map(|(_, d)| d.to_ascii_lowercase());
        let known = match company.as_deref() {
            Some(c) => ceevee_network::recruiters::is_firm(db, c).await?,
            None => false,
        };
        if known
            || ceevee_network::recruiters::classify(
                company.as_deref(),
                domain.as_deref(),
                None,
                body.as_deref().unwrap_or(""),
            )
            .is_some()
        {
            move_to_network(db, r.get("id")).await?;
            moved += 1;
        }
    }
    Ok(moved)
}

/// Throw away a job found in email. It leaves the board, its messages become unlinked mail in the
/// Inbox, and a later email about the same job does not bring it back.
pub async fn dismiss(db: &Db, id: i64) -> Result<()> {
    set_review(db, id, "dismissed").await?;
    // Remember the sender, so mail from them is not turned into another job.
    let senders: Vec<Option<String>> = sqlx::query_scalar(
        "SELECT from_addr FROM email_message WHERE application_id = ? AND direction = 'in'",
    )
    .bind(id)
    .fetch_all(db.pool())
    .await
    .map_err(db_err)?;
    let mut list = not_job_senders(db).await?;
    for s in senders.into_iter().flatten() {
        let s = s.trim().to_ascii_lowercase();
        if !s.is_empty() && !list.contains(&s) {
            list.push(s);
        }
    }
    sqlx::query("INSERT INTO setting (key, value) VALUES (?, ?) ON CONFLICT(key) DO UPDATE SET value = excluded.value")
        .bind(NOT_JOB_KEY)
        .bind(serde_json::to_string(&list).unwrap_or_else(|_| "[]".into()))
        .execute(db.pool())
        .await
        .map_err(db_err)?;
    sqlx::query("UPDATE email_message SET application_id = NULL WHERE application_id = ?")
        .bind(id)
        .execute(db.pool())
        .await
        .map_err(db_err)?;
    Ok(())
}
