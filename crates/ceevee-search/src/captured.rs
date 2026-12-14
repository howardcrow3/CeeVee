//! Jobs that reached CeeVee without a board feed: read from a job alert email, or captured by the
//! browser extension while the person browsed a search page. They are stored like any other
//! posting, de-duplicated and scored against the person's job types.

use ceevee_core::Result;
use ceevee_db::Db;

use crate::categories;
use crate::postings::{self, Ingest, NewPosting};

/// A site whose alert emails are understood.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    Indeed,
    LinkedIn,
}

impl Site {
    pub fn name(self) -> &'static str {
        match self {
            Self::Indeed => "Indeed",
            Self::LinkedIn => "LinkedIn",
        }
    }
    pub fn domain(self) -> &'static str {
        match self {
            Self::Indeed => "indeed.com",
            Self::LinkedIn => "linkedin.com",
        }
    }
    /// The label stored as the posting's source.
    pub fn source(self) -> &'static str {
        match self {
            Self::Indeed => "email:indeed",
            Self::LinkedIn => "email:linkedin",
        }
    }
}

/// The posting address for a link on `site`, in its plain form, or `None` when the link is not a job.
pub fn job_url(site: Site, href: &str) -> Option<String> {
    let lower = href.trim().to_lowercase();
    // The link must really be on the site: its host, not a word in the path or query.
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.rsplit('@').next()?.split(':').next()?;
    let root = site.domain();
    if host != root && !host.ends_with(&format!(".{root}")) {
        return None;
    }
    match site {
        Site::LinkedIn => {
            let i = lower.find("/jobs/view/")?;
            let id: String = lower[i + "/jobs/view/".len()..]
                .chars()
                .skip_while(|c| !c.is_ascii_digit() && *c != '/')
                .take_while(char::is_ascii_digit)
                .collect();
            // Some links read /jobs/view/title-at-company-3912345678.
            let id = if id.is_empty() {
                let slug: String = lower[i + "/jobs/view/".len()..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                    .collect();
                slug.rsplit('-')
                    .next()
                    .filter(|s| s.len() >= 6 && s.chars().all(|c| c.is_ascii_digit()))?
                    .to_string()
            } else {
                id
            };
            (id.len() >= 6).then(|| format!("https://www.linkedin.com/jobs/view/{id}"))
        }
        Site::Indeed => {
            let q = lower.split_once('?')?.1;
            let jk = q
                .split(['&', '#'])
                .find_map(|kv| kv.strip_prefix("jk="))
                .filter(|v| v.len() >= 8 && v.chars().all(|c| c.is_ascii_hexdigit()))?;
            Some(format!("https://www.indeed.com/viewjob?jk={jk}"))
        }
    }
}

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

/// A listing the browser extension read on a search page the person opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserJob {
    pub title: String,
    pub company: String,
    pub location: Option<String>,
    pub url: String,
}

/// The most listings accepted from one page.
pub const MAX_BROWSER_JOBS: usize = 100;

fn clip(s: &str, max: usize) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max)
        .collect()
}

/// Turn what the extension sent into postings. Nothing from the browser is trusted: each link must
/// be a job on Indeed or LinkedIn (and is reduced to its plain form), each text is trimmed, and
/// anything without a title and a company is dropped.
pub fn from_browser(jobs: &[BrowserJob]) -> Vec<NewPosting> {
    let mut out: Vec<NewPosting> = Vec::new();
    for j in jobs.iter().take(MAX_BROWSER_JOBS) {
        let Some(site) = [Site::Indeed, Site::LinkedIn]
            .into_iter()
            .find_map(|s| job_url(s, &j.url).map(|u| (s, u)))
        else {
            continue;
        };
        let (title, company) = (clip(&j.title, 140), clip(&j.company, 120));
        if title.is_empty() || company.is_empty() || out.iter().any(|p| p.url == site.1) {
            continue;
        }
        out.push(NewPosting {
            source: format!("browser:{}", site.0.source().trim_start_matches("email:")),
            url: site.1,
            company,
            title,
            location: j
                .location
                .as_deref()
                .map(|l| clip(l, 120))
                .filter(|l| !l.is_empty()),
            ..Default::default()
        });
    }
    out
}

#[cfg(test)]
mod tests;
