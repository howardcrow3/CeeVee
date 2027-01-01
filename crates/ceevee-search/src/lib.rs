//! Job search: application tracking, companies, postings with de-duplication, and rule-based
//! scoring against the user's job categories. Sources and the scheduler come in later milestones
//! (see docs/TECHNICAL_PLAN.md).

pub mod about;
pub mod alerts;
pub mod boards;
pub mod captured;
pub mod categories;
pub mod companies;
pub mod connectors;
pub mod directory;
pub mod discover;
pub mod fit;
pub mod hiring;
pub mod interview;
pub mod link;
pub mod pay;
pub mod postings;
pub mod record;
pub mod relevance;
pub mod remote_feeds;
pub mod resolve;
pub mod sheet_import;
pub mod sources;
pub mod starter;
pub mod tracker_export;
pub mod tracker_import;
pub mod tracking;
pub mod xml;

fn db_err(e: sqlx::Error) -> ceevee_core::Error {
    ceevee_core::Error::Database(e.to_string())
}

/// Lowercase words only, so "Sr. Engineer (Remote)" and "sr engineer remote" compare equal.
pub(crate) fn words(s: &str) -> String {
    s.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
