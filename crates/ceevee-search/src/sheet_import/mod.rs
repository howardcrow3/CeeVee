//! Importing job listings from a spreadsheet exported by a job site: read the file, find the
//! columns, drop what CeeVee already has, check every link is still alive (and repair the dead
//! ones from the company's own board), then add the jobs the person keeps. The companies in the
//! file are offered as companies to watch.

mod check;
mod mapping;
mod session;
mod table;

pub use check::{
    check_all, classify, detail_url, find_replacement, job_id, same_posting, url_key, Checked,
    LinkState,
};
pub use mapping::{ai_prompt, from_ai, guess, Mapping};
pub use session::{Counts, JobView, Progress, Session, View};
pub use table::{read, read_text, Cell, Table, MAX_ROWS};

use std::collections::{BTreeMap, HashSet};

use ceevee_core::{Error, Result};
use ceevee_db::Db;
use serde::{Deserialize, Serialize};

use crate::postings::{self, Ingest, NewPosting, State};
use crate::{companies, link, words};

/// One job from the file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Candidate {
    /// The row in the file, counting from 1, to point back at it.
    pub row: usize,
    pub company: String,
    pub title: String,
    pub location: Option<String>,
    pub url: Option<String>,
    pub description: Option<String>,
    pub about_company: Option<String>,
    pub pay: Option<String>,
}

/// The jobs in a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Extracted {
    pub candidates: Vec<Candidate>,
    /// Rows with no company or no title.
    pub skipped: usize,
    /// Rows that repeat an earlier row (same link, or same company, title and place).
    pub repeated: usize,
}

fn cell(row: &[Cell], i: Option<usize>) -> Option<&Cell> {
    i.and_then(|i| row.get(i))
}

fn text(row: &[Cell], i: Option<usize>) -> Option<String> {
    cell(row, i)
        .map(|c| c.text.trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn is_link(s: &str) -> bool {
    (s.starts_with("http://") || s.starts_with("https://")) && !s.contains(char::is_whitespace)
}

/// The job's link: the link column, else a link attached to the title, the company or any cell.
fn row_link(row: &[Cell], m: &Mapping) -> Option<String> {
    let from = |i: Option<usize>| {
        cell(row, i).and_then(|c| {
            c.link
                .clone()
                .or_else(|| Some(c.text.trim().to_string()).filter(|t| is_link(t)))
        })
    };
    from(m.url)
        .or_else(|| from(m.title))
        .or_else(|| from(m.company))
        .or_else(|| row.iter().find_map(|c| c.link.clone()))
        .filter(|l| is_link(l))
}

/// Read the jobs out of a table.
pub fn extract(t: &Table, m: &Mapping) -> Extracted {
    let mut out = Extracted::default();
    let mut seen_url: HashSet<String> = HashSet::new();
    let mut seen_job: HashSet<(String, String, String)> = HashSet::new();
    for (n, row) in t.rows.iter().enumerate().skip(m.header + 1) {
        let (Some(company), Some(title)) = (text(row, m.company), text(row, m.title)) else {
            if row.iter().any(|c| !c.text.is_empty()) {
                out.skipped += 1;
            }
            continue;
        };
        let url = row_link(row, m);
        let location = text(row, m.location);
        let job = (
            companies::normalize_name(&company),
            words(&title),
            words(location.as_deref().unwrap_or("")),
        );
        let key = url.as_deref().map(url_key);
        if key.as_ref().is_some_and(|k| seen_url.contains(k)) || seen_job.contains(&job) {
            out.repeated += 1;
            continue;
        }
        if let Some(k) = key {
            seen_url.insert(k);
        }
        seen_job.insert(job);
        let cap = |s: Option<String>| s.map(|s| s.chars().take(link::MAX_TEXT).collect::<String>());
        out.candidates.push(Candidate {
            row: n + 1,
            company,
            title,
            location,
            url,
            description: cap(text(row, m.description)),
            about_company: cap(text(row, m.about_company)),
            pay: text(row, m.pay),
        });
    }
    out
}

/// Which jobs CeeVee already has (by link, or company and title), without storing anything.
/// Returns the position of each known candidate.
pub async fn known(db: &Db, cands: &[Candidate]) -> Result<Vec<usize>> {
    let all = companies::list(db).await?;
    let mut out = Vec::new();
    for (i, c) in cands.iter().enumerate() {
        if let Some(u) = &c.url {
            if postings::url_known(db, u).await? {
                out.push(i);
                continue;
            }
        }
        let want = companies::normalize_name(&c.company);
        let Some(co) = all.iter().find(|k| {
            companies::normalize_name(&k.name) == want
                || k.aliases
                    .iter()
                    .any(|a| companies::normalize_name(a) == want)
        }) else {
            continue;
        };
        if postings::company_has(db, co.id, &c.title, c.location.as_deref()).await? {
            out.push(i);
        }
    }
    Ok(out)
}

/// One company in the file, for the "watch these companies?" offer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompanyOffer {
    pub name: String,
    /// How many of the file's jobs are at this company.
    pub jobs: usize,
    /// What the file says about the company.
    pub about: Option<String>,
    /// A link on the company's job board or site, to find the board from.
    pub sample_link: Option<String>,
    /// Already on the watch list.
    pub watched: bool,
}

/// The distinct companies of a list of jobs, most jobs first.
pub async fn company_offers(db: &Db, cands: &[Candidate]) -> Result<Vec<CompanyOffer>> {
    let watched: HashSet<String> = companies::list(db)
        .await?
        .into_iter()
        .filter(|c| c.status == companies::Status::Watchlist)
        .flat_map(|c| std::iter::once(c.name).chain(c.aliases))
        .map(|n| companies::normalize_name(&n))
        .collect();
    let mut by: BTreeMap<String, CompanyOffer> = BTreeMap::new();
    for c in cands {
        let key = companies::normalize_name(&c.company);
        let o = by.entry(key.clone()).or_insert_with(|| CompanyOffer {
            name: c.company.clone(),
            jobs: 0,
            about: None,
            sample_link: None,
            watched: watched.contains(&key),
        });
        o.jobs += 1;
        o.about = o.about.take().or_else(|| c.about_company.clone());
        o.sample_link = o.sample_link.take().or_else(|| c.url.clone());
    }
    let mut v: Vec<_> = by.into_values().collect();
    v.sort_by(|a, b| b.jobs.cmp(&a.jobs).then_with(|| a.name.cmp(&b.name)));
    Ok(v)
}

/// What adding the chosen jobs did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Summary {
    pub added: usize,
    /// Already in CeeVee, so left alone.
    pub existing: usize,
    /// From a company the person blocked.
    pub blocked: usize,
    /// Chosen, but with no link to store it under.
    #[serde(default)]
    pub no_link: usize,
}

/// Add jobs to CeeVee as saved jobs. `url` is the address to store (the checked one).
pub async fn add_jobs(db: &Db, jobs: &[(Candidate, String)], now: &str) -> Result<Summary> {
    let mut s = Summary::default();
    for (c, url) in jobs {
        let p = NewPosting {
            source: "import".into(),
            url: url.clone(),
            company: c.company.clone(),
            title: c.title.clone(),
            location: c.location.clone(),
            level: None,
            pay: c.pay.clone(),
            body: c.description.clone(),
        };
        match postings::ingest(db, &p, now).await.map_err(|e| match e {
            Error::Invalid(m) => Error::Invalid(m),
            e => e,
        })? {
            Ingest::New(id) => {
                postings::set_state(db, id, State::Saved).await?;
                s.added += 1;
            }
            Ingest::Duplicate(_) => s.existing += 1,
            Ingest::Blocked => s.blocked += 1,
        }
    }
    Ok(s)
}

#[cfg(test)]
mod tests;
