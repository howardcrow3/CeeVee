//! Is this mail about the person's job application, or does it only mention the company? A
//! company someone applied to also sends receipts, offers and product news, and newsletters write
//! about it every day. Knowing the sender or finding the name in the subject is not enough: the
//! mail itself has to say something about a hiring process.

use std::collections::HashSet;

use ceevee_core::{Error, Result};
use ceevee_db::Db;
use sqlx::Row;

use crate::detect;
use crate::filter::KNOWN_ATS_DOMAINS;
use crate::label::clip;
use crate::parse::ParsedMail;

/// Words written to a candidate about their own application. A newsletter does not say these,
/// so they count even in mail sent to a list (many hiring systems add an unsubscribe link).
const TO_A_CANDIDATE: &[&str] = &[
    "you for applying",
    "thanks for applying",
    "you for your application",
    "thanks for your application",
    "received your application",
    "receipt of your application",
    "reviewed your application",
    "reviewing your application",
    "considering your application",
    "regarding your application",
    "about your application",
    "update on your application",
    "status of your application",
    "with your application",
    "your recent application",
    "your job application",
    "your application for the",
    "your application has been received",
    "your application was received",
    "application received",
    "your candidacy",
    "you applied for",
    "you applied to",
    "you recently applied",
    "your interest in joining",
    "your interest in working",
    "other candidates",
    "invite you to interview",
    "invite you to an interview",
    "like to interview you",
    "interview with you",
    "schedule your interview",
    "your interview with",
    "your upcoming interview",
    "interview invitation",
    "interview confirmation",
    "offer of employment",
    "pleased to offer you",
    "extend you an offer",
    "came across your profile",
    "found your profile",
];

/// The same, in a subject line, where "your application to Acme" is not about software.
const IN_SUBJECT: &[&str] = &[
    "your application to ",
    "your application for ",
    "your application at ",
    "your application with ",
];

/// Text that marks mail sent to a list. Used with the mail headers, and on its own for stored
/// mail, whose headers are not kept.
const LIST_TEXT: &[&str] = &[
    "unsubscribe",
    "view in browser",
    "view in your browser",
    "view this email in",
    "view online",
    "email preferences",
    "manage preferences",
    "manage your preferences",
    "manage your subscription",
];

/// First part of an address no person writes from.
const AUTOMATED: &[&str] = &[
    "noreply",
    "no-reply",
    "no_reply",
    "donotreply",
    "do-not-reply",
    "news",
    "newsletter",
    "notification",
    "notifications",
    "notify",
    "alerts",
    "marketing",
    "updates",
    "billing",
    "receipts",
    "invoice",
    "account",
    "accounts",
    "mailer",
    "digest",
    "promo",
    "offers",
    "store",
    "orders",
];

/// How much of the body is read. Newsletters are long; hiring mail says what it is early.
const SCAN: usize = 3000;

/// Lowercase, single spaces, plain apostrophes, so a line break does not hide a phrase.
fn flat(s: &str) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .replace('\u{2019}', "'")
        .to_lowercase()
}

fn any(text: &str, list: &[&str]) -> bool {
    list.iter().any(|p| text.contains(p))
}

/// The mail speaks to the person as a candidate.
pub fn to_a_candidate(mail: &ParsedMail) -> bool {
    let subject = flat(&mail.subject);
    any(&subject, IN_SUBJECT)
        || any(&subject, TO_A_CANDIDATE)
        || any(&flat(clip(&mail.body, SCAN)), TO_A_CANDIDATE)
}

fn to_a_list(mail: &ParsedMail) -> bool {
    mail.bulk || any(&flat(&mail.body), LIST_TEXT)
}

fn automated(mail: &ParsedMail) -> bool {
    let local = mail
        .from_address
        .as_deref()
        .and_then(|a| a.split('@').next())
        .unwrap_or("")
        .to_ascii_lowercase();
    local
        .split(['+', '.'])
        .any(|part| AUTOMATED.contains(&part))
}

/// The mail says something about a hiring process. Mail to a list has to speak to the person as
/// a candidate; other mail may also just read like a job-search message.
pub fn hiring(mail: &ParsedMail) -> bool {
    to_a_candidate(mail) || (!to_a_list(mail) && detect::score(mail) >= detect::ASK_MODEL)
}

fn on_domain(mail: &ParsedMail, is: impl Fn(&str) -> bool) -> bool {
    [mail.from_domain(), mail.reply_to_domain()]
        .iter()
        .flatten()
        .any(|d| is(d))
}

fn within(domain: &str, parent: &str) -> bool {
    domain == parent || domain.ends_with(&format!(".{parent}"))
}

/// Whether mail that matches a tracked company belongs with the job search. Replies in a known
/// conversation and mail from hiring systems do. A person writing from the company does too, as
/// "can you talk Tuesday?" has no hiring word in it. Everything else has to be about hiring.
pub fn belongs(mail: &ParsedMail, known: &HashSet<String>, companies: &HashSet<String>) -> bool {
    mail.references.iter().any(|r| known.contains(r))
        || on_domain(mail, |d| KNOWN_ATS_DOMAINS.iter().any(|a| within(d, a)))
        || hiring(mail)
        || (on_domain(mail, |d| companies.iter().any(|c| within(d, c)))
            && !to_a_list(mail)
            && !automated(mail)
            && detect::score(mail) >= 0)
}

/// Whether `name` appears in `text` as whole words, so "Meta" is not found in "metadata". Both
/// are lowercase.
pub fn names(text: &str, name: &str) -> bool {
    let edge = |c: Option<char>| !c.is_some_and(char::is_alphanumeric);
    name.chars().count() >= 3
        && text.match_indices(name).any(|(i, m)| {
            edge(text[..i].chars().next_back()) && edge(text[i + m.len()..].chars().next())
        })
}

fn db_err(e: impl std::fmt::Display) -> Error {
    Error::Database(e.to_string())
}

const TIDIED: &str = "mail.links_tidied";

/// Take mail that is not about the job off applications. It was attached before CeeVee checked
/// what the mail says. Runs once. The messages are kept, marked `not_job`, and leave the Inbox;
/// changes they asked for that still wait for an answer are withdrawn. The message that started
/// an application stays, and so does mail from senders that only a person could have linked.
/// Returns how many were taken off.
pub async fn tidy_links_once(db: &Db) -> Result<u32> {
    let done: Option<String> = sqlx::query_scalar("SELECT value FROM setting WHERE key = ?")
        .bind(TIDIED)
        .fetch_optional(db.pool())
        .await
        .map_err(db_err)?;
    if done.is_some() {
        return Ok(0);
    }
    let companies = crate::store::company_domains(db).await?;
    let rows = sqlx::query(
        "SELECT m.id, m.message_id, m.refs, m.from_name, m.from_addr, m.subject, m.body, \
                m.application_id, LOWER(COALESCE(c.name, '')) AS company, \
                (a.origin = 'email' AND m.id = (SELECT MIN(id) FROM email_message \
                   WHERE application_id = a.id)) AS started \
         FROM email_message m JOIN application a ON a.id = m.application_id \
         LEFT JOIN company c ON c.id = a.company_id \
         WHERE m.kind = 'employer' AND m.direction = 'in' ORDER BY m.id",
    )
    .fetch_all(db.pool())
    .await
    .map_err(db_err)?;
    // Mail the person sent is a known conversation; mail that stays attached joins it below, so
    // a wrongly attached newsletter does not vouch for the next issue.
    let mut known: HashSet<String> =
        sqlx::query_scalar("SELECT message_id FROM email_message WHERE direction = 'out'")
            .fetch_all(db.pool())
            .await
            .map_err(db_err)?
            .into_iter()
            .collect();
    let mut off: Vec<i64> = vec![];
    for r in &rows {
        let mail = ParsedMail {
            message_id: None,
            references: serde_json::from_str(&r.get::<String, _>("refs")).unwrap_or_default(),
            from_name: r.get("from_name"),
            from_address: r.get("from_addr"),
            reply_to: None,
            subject: r.get::<Option<String>, _>("subject").unwrap_or_default(),
            sent_at: None,
            body: r.get::<Option<String>, _>("body").unwrap_or_default(),
            html: None,
            bulk: false,
        };
        // Only these could have been attached by the company match alone.
        let by_company = on_domain(&mail, |d| companies.iter().any(|c| within(d, c)))
            || names(&mail.subject.to_lowercase(), &r.get::<String, _>("company"))
            || to_a_list(&mail);
        if r.get::<i64, _>("started") != 0 || !by_company || belongs(&mail, &known, &companies) {
            known.insert(r.get("message_id"));
        } else {
            off.push(r.get("id"));
        }
    }
    let mut tx = db.pool().begin().await.map_err(db_err)?;
    for id in &off {
        sqlx::query(
            "UPDATE email_message SET application_id = NULL, label = 'not_job', \
             suggested_status = NULL, needs_reply = 0 WHERE id = ?",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
        sqlx::query(
            "UPDATE proposal SET state = 'expired', \
             decided_at = strftime('%Y-%m-%dT%H:%M:%fZ','now') \
             WHERE kind = 'mail_status' AND state = 'pending' \
             AND json_extract(payload, '$.message_id') = ?",
        )
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    }
    sqlx::query("INSERT OR REPLACE INTO setting (key, value) VALUES (?, '1')")
        .bind(TIDIED)
        .execute(&mut *tx)
        .await
        .map_err(db_err)?;
    tx.commit().await.map_err(db_err)?;
    tracing::info!(
        "mail: took {} unrelated messages off applications",
        off.len()
    );
    Ok(off.len() as u32)
}
