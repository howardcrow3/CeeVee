//! Write the application list out as a CSV, so the person can open it in a spreadsheet, keep a
//! copy, or move to another tracker. The columns use the same names the importer reads, so a file
//! exported here imports back without losing a row.

use ceevee_core::{Error, Result};
use ceevee_db::Db;

use crate::{companies, postings, tracking};

/// The header row, in order.
pub const HEADER: [&str; 11] = [
    "Company",
    "Job Title",
    "Status",
    "Applied",
    "Interview",
    "Deadline",
    "Follow up",
    "Excitement",
    "Location",
    "Job URL",
    "Added",
];

/// Every tracked application as CSV text, in board order, with a header row.
pub async fn export_csv(db: &Db) -> Result<String> {
    let mut w = csv::Writer::from_writer(Vec::new());
    w.write_record(HEADER)
        .map_err(|e| Error::Invalid(e.to_string()))?;
    for a in tracking::list(db, &tracking::Filter::default()).await? {
        let posting = match a.posting_id {
            Some(p) => postings::get(db, p).await.ok(),
            None => None,
        };
        let company = match a.company_id.or(posting.as_ref().and_then(|p| p.company_id)) {
            Some(c) => companies::get(db, c).await.ok().map(|c| c.name),
            None => None,
        };
        // A job added by hand has no real address, only a made-up key; leave that out.
        let url = posting
            .as_ref()
            .map(|p| p.url.as_str())
            .filter(|u| !u.starts_with("manual:"))
            .unwrap_or("");
        w.write_record([
            cell(company.as_deref().unwrap_or("")),
            cell(posting.as_ref().map_or("", |p| p.title.as_str())),
            a.status.as_str().to_string(),
            a.applied_at.as_deref().map_or(String::new(), day),
            a.next_interview_at.as_deref().unwrap_or("").to_string(),
            a.deadline.clone().unwrap_or_default(),
            a.follow_up_on.clone().unwrap_or_default(),
            a.excitement.map_or(String::new(), |n| n.to_string()),
            cell(
                posting
                    .as_ref()
                    .and_then(|p| p.location.as_deref())
                    .unwrap_or(""),
            ),
            cell(url),
            day(&a.created_at),
        ])
        .map_err(|e| Error::Invalid(e.to_string()))?;
    }
    let bytes = w.into_inner().map_err(|e| Error::Invalid(e.to_string()))?;
    String::from_utf8(bytes).map_err(|e| Error::Invalid(e.to_string()))
}

/// The date part of an ISO timestamp.
fn day(iso: &str) -> String {
    iso.get(..10).unwrap_or(iso).to_string()
}

/// A text cell that a spreadsheet will not run as a formula: a value that starts with `=`, `+`,
/// `-` or `@` gets a leading apostrophe.
fn cell(s: &str) -> String {
    match s.chars().next() {
        Some('=' | '+' | '-' | '@') => format!("'{s}"),
        _ => s.to_string(),
    }
}

#[cfg(test)]
mod tests;
