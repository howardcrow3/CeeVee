//! Keeping Jobs relevant: a job must fit at least one job type to be kept, and when the person has
//! no job type that fits, CeeVee suggests some from their mail, applications and profile.

use crate::sources::BoardKind;
use crate::{categories, db_err, words};
use ceevee_core::Result;
use ceevee_db::Db;
use serde::{Deserialize, Serialize};
use sqlx::Row;
use std::collections::HashMap;

const CLEANED: &str = "search.relevance_cleanup";

fn board_sources() -> Vec<&'static str> {
    BoardKind::ALL.iter().map(|k| k.as_str()).collect()
}

/// Ids of crawled postings (from company boards) that nobody touched and that fit no active job
/// type. Postings you saved, applied to, or added yourself are never listed.
pub async fn unmatched_ids(db: &Db) -> Result<Vec<i64>> {
    let cats = categories::list(db).await?;
    let marks = vec!["?"; BoardKind::ALL.len()].join(",");
    let sql = format!(
        "SELECT id, title, location, pay, body FROM posting \
         WHERE state = 'new' AND source IN ({marks}) \
         AND id NOT IN (SELECT posting_id FROM application WHERE posting_id IS NOT NULL)"
    );
    let mut q = sqlx::query(&sql);
    for s in board_sources() {
        q = q.bind(s);
    }
    let rows = q.fetch_all(db.pool()).await.map_err(db_err)?;
    Ok(rows
        .iter()
        .filter(|r| {
            !categories::fits_any(
                &cats,
                &r.get::<String, _>("title"),
                r.get::<Option<String>, _>("location").as_deref(),
                r.get::<Option<String>, _>("pay").as_deref(),
                r.get::<Option<String>, _>("body").as_deref(),
            )
        })
        .map(|r| r.get("id"))
        .collect())
}

/// Delete the postings [`unmatched_ids`] finds. Returns how many were removed.
pub async fn purge_unmatched(db: &Db) -> Result<usize> {
    let ids = unmatched_ids(db).await?;
    for id in &ids {
        sqlx::query("DELETE FROM posting WHERE id = ?")
            .bind(id)
            .execute(db.pool())
            .await
            .map_err(db_err)?;
    }
    Ok(ids.len())
}

/// The one-time cleanup for jobs found before the rule existed. Returns how many were removed, or
/// `None` when it already ran.
pub async fn cleanup_once(db: &Db) -> Result<Option<usize>> {
    let done: Option<String> = sqlx::query_scalar("SELECT value FROM setting WHERE key = ?")
        .bind(CLEANED)
        .fetch_optional(db.pool())
        .await
        .map_err(db_err)?;
    if done.is_some() {
        return Ok(None);
    }
    let n = purge_unmatched(db).await?;
    sqlx::query("INSERT INTO setting (key, value) VALUES (?, 'done')")
        .bind(CLEANED)
        .execute(db.pool())
        .await
        .map_err(db_err)?;
    Ok(Some(n))
}

/// A job type CeeVee suggests, with the evidence for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Suggestion {
    /// Name for the job type, such as "Product Manager".
    pub name: String,
    /// The job title it would look for.
    pub title: String,
    /// One sentence on where it came from.
    pub why: String,
}

const LEVELS: &[&str] = &[
    "senior",
    "sr",
    "jr",
    "junior",
    "staff",
    "principal",
    "lead",
    "associate",
    "i",
    "ii",
    "iii",
    "iv",
    "intern",
    "head",
    "chief",
    "vp",
    "svp",
    "evp",
    "avp",
    "director",
    "of",
    "the",
];

/// The core of a job title, without level words or what follows a dash, comma or bracket.
pub fn core_title(raw: &str) -> Option<String> {
    let first = raw
        .split(['(', ',', '|', '/', '–', '—', '-', ':', '@'])
        .next()
        .unwrap_or("");
    let kept: Vec<String> = words(first)
        .split(' ')
        .filter(|w| !w.is_empty() && !LEVELS.contains(w))
        .map(str::to_string)
        .collect();
    if kept.is_empty() || kept.len() > 4 {
        return None;
    }
    Some(kept.join(" "))
}

/// Page and button labels that get scraped as a job title but are never a role.
const NOT_A_ROLE: &[&str] = &[
    "contact",
    "contact us",
    "about",
    "about us",
    "careers",
    "career",
    "jobs",
    "job",
    "home",
    "help",
    "support",
    "faq",
    "privacy",
    "privacy policy",
    "terms",
    "terms of service",
    "terms and conditions",
    "unsubscribe",
    "sign in",
    "log in",
    "login",
    "sign up",
    "register",
    "apply",
    "apply now",
    "view job",
    "view jobs",
    "learn more",
    "read more",
    "click here",
    "news",
    "blog",
    "press",
    "team",
    "our team",
    "our story",
    "menu",
    "search",
    "search jobs",
    "job alert",
    "job alerts",
    "notification",
    "notifications",
    "settings",
    "account",
    "email",
    "update",
    "updates",
    "application",
    "your application",
    "thank you",
    "no reply",
    "noreply",
    "linkedin",
    "indeed",
    "greenhouse",
    "lever",
    "workday",
    "recruiting",
    "human resources",
];

/// Words that end a real job title ("Product Manager", "Data Engineer").
const ROLE_NOUNS: &[&str] = &[
    "engineer",
    "developer",
    "designer",
    "manager",
    "analyst",
    "scientist",
    "architect",
    "consultant",
    "specialist",
    "coordinator",
    "administrator",
    "assistant",
    "accountant",
    "recruiter",
    "writer",
    "editor",
    "producer",
    "strategist",
    "technician",
    "representative",
    "officer",
    "executive",
    "nurse",
    "teacher",
    "lawyer",
    "attorney",
    "counsel",
    "controller",
    "auditor",
    "advisor",
    "adviser",
    "planner",
    "buyer",
    "researcher",
    "programmer",
    "administrator",
    "operator",
    "supervisor",
    "pharmacist",
    "therapist",
    "electrician",
    "mechanic",
    "driver",
    "chef",
    "cashier",
    "paralegal",
    "marketer",
    "evangelist",
    "tester",
    "founder",
    "president",
    "partner",
    "associate",
    "agent",
    "owner",
    "lead",
    "head",
];

/// Whether a scraped string looks like a job title rather than a link label or footer text.
pub fn is_role_title(raw: &str) -> bool {
    let w = words(raw);
    if w.is_empty() || NOT_A_ROLE.contains(&w.as_str()) {
        return false;
    }
    let n = w.split(' ').count();
    // Longer than a title, or shaped like a sentence or an address.
    n <= 8 && !raw.contains('@') && !raw.to_lowercase().starts_with("http")
}

/// Whether the text has a word that names a role ("Senior Product Manager", "VP of Product").
pub fn names_a_role(raw: &str) -> bool {
    words(raw).split(' ').any(|w| {
        ROLE_NOUNS.contains(&w)
            || matches!(
                w,
                "vp" | "svp"
                    | "evp"
                    | "avp"
                    | "director"
                    | "chief"
                    | "intern"
                    | "ceo"
                    | "cfo"
                    | "cto"
                    | "coo"
                    | "cpo"
                    | "cmo"
            )
    })
}

/// A core title strong enough to suggest as a job type: two or more words, or one that names a role.
fn suggestible(core: &str) -> bool {
    if !is_role_title(core) {
        return false;
    }
    let mut it = core.split(' ');
    match (it.next(), it.next()) {
        (Some(_), Some(_)) => true,
        (Some(w), None) => ROLE_NOUNS.contains(&w),
        _ => false,
    }
}

fn dismissed_key(title: &str) -> String {
    format!("jobtype.dismissed.{}", words(title))
}

/// Stop suggesting a job type. It stays dismissed.
pub async fn dismiss_job_type(db: &Db, title: &str) -> Result<()> {
    if words(title).is_empty() {
        return Ok(());
    }
    sqlx::query("INSERT OR REPLACE INTO setting (key, value) VALUES (?, '1')")
        .bind(dismissed_key(title))
        .execute(db.pool())
        .await
        .map_err(db_err)?;
    Ok(())
}

fn title_case(s: &str) -> String {
    s.split(' ')
        .map(|w| {
            if matches!(
                w,
                "svp" | "evp" | "avp" | "vp" | "qa" | "hr" | "it" | "ux" | "ui" | "sre"
            ) {
                return w.to_uppercase();
            }
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

#[derive(Default)]
struct Tally {
    weight: u32,
    mail: u32,
    applications: u32,
    profile: u32,
}

/// Up to five job types worth adding, from jobs that reached the person by email, the jobs they
/// applied to, and their profile. Titles already covered by a job type are left out.
pub async fn suggest_job_types(db: &Db) -> Result<Vec<Suggestion>> {
    let mut tally: HashMap<String, Tally> = HashMap::new();
    let boards = board_sources();

    // Jobs that arrived by email, captured from pages, or added by hand.
    let rows = sqlx::query("SELECT title, source FROM posting WHERE state != 'dismissed'")
        .fetch_all(db.pool())
        .await
        .map_err(db_err)?;
    for r in &rows {
        let source: String = r.get("source");
        if boards.contains(&source.as_str()) {
            continue;
        }
        if let Some(t) = core_title(&r.get::<String, _>("title")) {
            let e = tally.entry(t).or_default();
            e.weight += 2;
            e.mail += 1;
        }
    }
    let rows =
        sqlx::query("SELECT p.title FROM application a JOIN posting p ON p.id = a.posting_id")
            .fetch_all(db.pool())
            .await
            .map_err(db_err)?;
    for r in &rows {
        if let Some(t) = core_title(&r.get::<String, _>("title")) {
            let e = tally.entry(t).or_default();
            e.weight += 3;
            e.applications += 1;
        }
    }
    let mut mine: Vec<(String, u32)> =
        sqlx::query("SELECT title FROM profile_entry WHERE kind = 'experience'")
            .fetch_all(db.pool())
            .await
            .map_err(db_err)?
            .iter()
            .map(|r| (r.get::<String, _>("title"), 1))
            .collect();
    if let Some(h) =
        sqlx::query_scalar::<_, Option<String>>("SELECT headline FROM profile WHERE id = 1")
            .fetch_optional(db.pool())
            .await
            .map_err(db_err)?
            .flatten()
    {
        mine.push((h, 2));
    }
    for (title, w) in mine {
        if let Some(t) = core_title(&title) {
            let e = tally.entry(t).or_default();
            e.weight += w;
            e.profile += 1;
        }
    }

    let existing: Vec<String> = categories::list(db)
        .await?
        .iter()
        .flat_map(|c| c.criteria.titles.iter().map(|t| words(t)))
        .collect();
    let covered = |t: &str| {
        existing.iter().any(|e| {
            !e.is_empty()
                && (format!(" {e} ").contains(&format!(" {t} "))
                    || format!(" {t} ").contains(&format!(" {e} ")))
        })
    };
    let dismissed: Vec<String> =
        sqlx::query_scalar("SELECT key FROM setting WHERE key LIKE 'jobtype.dismissed.%'")
            .fetch_all(db.pool())
            .await
            .map_err(db_err)?;
    // One job from mail alone is too weak: it needs an application, the profile, or two mail jobs.
    let strong = |y: &Tally| y.applications > 0 || y.profile > 0 || y.mail >= 2;
    let mut ranked: Vec<(String, Tally)> = tally
        .into_iter()
        .filter(|(t, y)| {
            suggestible(t) && strong(y) && !covered(t) && !dismissed.contains(&dismissed_key(t))
        })
        .collect();
    ranked.sort_by(|a, b| b.1.weight.cmp(&a.1.weight).then(a.0.cmp(&b.0)));
    Ok(ranked
        .into_iter()
        .take(5)
        .map(|(t, y)| {
            let mut parts = Vec::new();
            let plural =
                |n: u32, one: &str, many: &str| format!("{n} {}", if n == 1 { one } else { many });
            if y.mail > 0 {
                parts.push(plural(y.mail, "job from your mail", "jobs from your mail"));
            }
            if y.applications > 0 {
                parts.push(plural(y.applications, "application", "applications"));
            }
            if y.profile > 0 {
                parts.push("your profile".to_string());
            }
            Suggestion {
                name: title_case(&t),
                why: format!("Found in {}.", parts.join(", ")),
                title: t,
            }
        })
        .collect())
}

#[cfg(test)]
mod tests;
