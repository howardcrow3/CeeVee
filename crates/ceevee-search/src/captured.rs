//! Jobs that reached CeeVee without a board feed: read from a job alert email, or captured by the
//! browser extension while the person browsed a search page. They are stored like any other
//! posting, de-duplicated and scored against the person's job types.

use ceevee_core::Result;
use ceevee_db::Db;

use crate::categories;
use crate::postings::{self, Ingest, NewPosting};

/// What storing a batch did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Stored {
    pub new: u32,
    pub duplicates: u32,
    pub blocked: u32,
}

/// Store these postings and score the new ones. `now` is ISO-8601 UTC.
pub async fn store(db: &Db, postings: &[NewPosting], now: &str) -> Result<Stored> {
    let mut out = Stored::default();
    for p in postings {
        match postings::ingest(db, p, now).await? {
            Ingest::New(id) => {
                categories::score_posting(db, id).await?;
                out.new += 1;
            }
            Ingest::Duplicate(_) => out.duplicates += 1,
            Ingest::Blocked => out.blocked += 1,
        }
    }
    Ok(out)
}
