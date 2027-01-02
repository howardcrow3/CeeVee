//! "Add a job board": the person gives any job site or saved search, and CeeVee picks the best way to
//! follow it.
//!
//! In order of preference:
//! 1. **Read directly**: a supported board system (Greenhouse, Lever, Ashby, Workday) is added as a
//!    watched company and read on every search.
//! 2. **Email alert**: Indeed and LinkedIn forbid automated reading, so CeeVee never visits them. The
//!    person turns on the site's own "email me new jobs" alert and CeeVee reads those emails.
//! 3. **Browser capture**: the CeeVee browser extension sends the listings on a search page the person
//!    opens themselves.
//! 4. Otherwise CeeVee says plainly that it cannot follow the site yet, and the request is counted so
//!    we know what to build next.
//!
//! Every request is counted by site domain and method (never the full address or any search text) in
//! the anonymous usage statistics; see [`record_request`].

use std::collections::BTreeMap;

use ceevee_core::{Error, Result};
use ceevee_db::Db;
use serde::{Deserialize, Serialize};

use crate::resolve;
use crate::sources::{BoardKind, Fetcher};

/// How a requested site is followed. The names are the ones the usage statistics use.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Method {
    /// A supported board system, read on every search.
    Direct,
    /// An open feed or API.
    Feed,
    /// The site's job alert emails, read from the person's inbox.
    EmailAlert,
    /// Listings captured by the browser extension while the person browses.
    Extension,
    /// Cannot be followed yet.
    Unsupported,
}

impl Method {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Direct => "direct",
            Self::Feed => "feed",
            Self::EmailAlert => "email_alert",
            Self::Extension => "extension",
            Self::Unsupported => "unsupported",
        }
    }
}

/// A site CeeVee knows how to follow without reading it directly.
struct Known {
    domain: &'static str,
    name: &'static str,
    /// Where the person turns on an email alert.
    alert_page: &'static str,
    steps: &'static [&'static str],
}

const KNOWN: &[Known] = &[
    Known {
        domain: "indeed.com",
        name: "Indeed",
        alert_page: "https://www.indeed.com/",
        steps: &[
            "On Indeed, search for the job and place you want.",
            "Turn on \"Get new jobs for this search by email\" and use the email address you connected to CeeVee.",
            "CeeVee reads those emails the next time it checks your inbox and adds the jobs to your list.",
        ],
    },
    Known {
        domain: "linkedin.com",
        name: "LinkedIn",
        alert_page: "https://www.linkedin.com/jobs/",
        steps: &[
            "On LinkedIn, search for the job and place you want.",
            "Turn on the \"Job alert\" switch at the top of the results and choose email.",
            "CeeVee reads those emails the next time it checks your inbox and adds the jobs to your list.",
        ],
    },
];

/// What CeeVee will do with a requested site.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Plan {
    /// The site's bare domain, such as `indeed.com`. `None` when the input was not a site.
    pub domain: Option<String>,
    /// What to call it.
    pub name: String,
    pub method: Method,
    /// What the person does next, one plain sentence each (email alert only).
    pub steps: Vec<String>,
    /// A page to open to do those steps.
    pub open_url: Option<String>,
    /// A job board system found in the link, for `Method::Direct`.
    pub board: Option<(BoardKind, String)>,
    /// Whether the browser extension can also capture this site.
    pub extension_too: bool,
}

/// Two-part endings such as `co.uk`, so `jobs.example.co.uk` becomes `example.co.uk`.
const SECOND_LEVEL: &[&str] = &["co", "com", "org", "net", "gov", "ac", "edu"];

/// Endings that never belong to a public site.
const PRIVATE_ENDINGS: &[&str] = &[
    "local",
    "internal",
    "lan",
    "home",
    "corp",
    "localhost",
    "test",
];

/// The host of a link or bare domain, lowercase and without `www.`, a port or a login.
fn host_of(input: &str) -> Option<String> {
    let t = input.trim();
    let t = t
        .strip_prefix("https://")
        .or_else(|| t.strip_prefix("http://"))
        .unwrap_or(t);
    let host = t.split(['/', '?', '#']).next()?;
    let host = host.rsplit('@').next()?;
    let host = host.split(':').next()?.to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    (host.contains('.')).then_some(host)
}

/// The bare domain of a site address: the last two parts, three for endings like `co.uk`. `None` for
/// anything that is not a public site name (an IP address, an intranet name, a single word).
pub fn site_domain(input: &str) -> Option<String> {
    let host = host_of(input)?;
    let labels: Vec<&str> = host.split('.').collect();
    let ok = labels.iter().all(|l| {
        !l.is_empty()
            && l.len() <= 42
            && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !l.starts_with('-')
            && !l.ends_with('-')
    });
    let tld = *labels.last()?;
    if !ok
        || labels.len() < 2
        || !tld.chars().all(|c| c.is_ascii_alphabetic())
        || !(2..=24).contains(&tld.len())
        || PRIVATE_ENDINGS.contains(&tld)
    {
        return None;
    }
    let n = labels.len();
    let keep = if n >= 3 && tld.len() == 2 && SECOND_LEVEL.contains(&labels[n - 2]) {
        3
    } else {
        2
    };
    let domain = labels[n - keep..].join(".");
    (domain.len() <= 60).then_some(domain)
}

fn is_site(domain: &str, known: &str) -> bool {
    domain == known
}

fn looks_like_site(s: &str) -> bool {
    let t = s.trim();
    t.starts_with("http://") || t.starts_with("https://") || site_domain(t).is_some()
}

/// Decide how to follow `input`: a job site, a saved-search link, or the name of a well-known site.
pub fn plan(input: &str) -> Plan {
    let t = input.trim();
    // A well-known name such as "indeed" or "LinkedIn jobs".
    let by_name = KNOWN.iter().find(|k| {
        let w = crate::words(t);
        let first = w.split(' ').next().unwrap_or("");
        !looks_like_site(t) && first == k.name.to_lowercase()
    });
    let domain = if looks_like_site(t) {
        site_domain(t)
    } else {
        by_name.map(|k| k.domain.to_string())
    };
    if let Some((kind, token)) = resolve::board_from_url(t) {
        return Plan {
            domain: domain.clone(),
            name: domain.clone().unwrap_or_else(|| "this job board".into()),
            method: Method::Direct,
            steps: vec![],
            open_url: None,
            board: Some((kind, token)),
            extension_too: false,
        };
    }
    if let Some(sys) = crate::captured::no_feed_system(t) {
        return Plan {
            domain: domain.clone(),
            name: sys.name().into(),
            method: Method::Extension,
            steps: vec![
                format!("Open the careers page ({} has no public job feed, so CeeVee cannot read it itself).", sys.name()),
                "Install the CeeVee browser extension if you have not, and connect it in Settings.".into(),
                "On the jobs list, press the CeeVee button at the bottom right to send the jobs shown to CeeVee.".into(),
            ],
            open_url: t.starts_with("http").then(|| t.to_string()),
            board: None,
            extension_too: true,
        };
    }
    if let Some(k) = domain
        .as_deref()
        .and_then(|d| KNOWN.iter().find(|k| is_site(d, k.domain)))
    {
        return Plan {
            domain: domain.clone(),
            name: k.name.into(),
            method: Method::EmailAlert,
            steps: k.steps.iter().map(|s| s.to_string()).collect(),
            open_url: Some(k.alert_page.into()),
            board: None,
            extension_too: true,
        };
    }
    Plan {
        name: domain.clone().unwrap_or_else(|| "that site".into()),
        domain,
        method: Method::Unsupported,
        steps: vec![],
        open_url: None,
        board: None,
        extension_too: false,
    }
}

/// A job site the person asked CeeVee to follow.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Followed {
    pub domain: String,
    pub name: String,
    pub method: Method,
    /// ISO-8601 UTC.
    pub added: String,
}

const FOLLOWED_KEY: &str = "job_boards";
/// Counts waiting for the next usage summary: `{ "indeed.com": { "email_alert": 2 } }`.
pub const USAGE_KEY: &str = "usage.boards";
/// Most distinct sites kept between summaries.
const USAGE_MAX_SITES: usize = 60;

/// Sites the person follows by email alert or extension capture. Board systems read directly are
/// ordinary watched companies and are not listed here.
pub async fn followed(db: &Db) -> Result<Vec<Followed>> {
    let raw = db.get_setting(FOLLOWED_KEY).await?;
    Ok(raw
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default())
}

pub async fn stop_following(db: &Db, domain: &str) -> Result<()> {
    let mut list = followed(db).await?;
    list.retain(|f| f.domain != domain);
    db.set_setting(
        FOLLOWED_KEY,
        &serde_json::to_string(&list).unwrap_or_default(),
    )
    .await
}

async fn follow(db: &Db, f: Followed) -> Result<()> {
    let mut list = followed(db).await?;
    list.retain(|x| x.domain != f.domain);
    list.push(f);
    db.set_setting(
        FOLLOWED_KEY,
        &serde_json::to_string(&list).unwrap_or_default(),
    )
    .await
}

/// Count one request for the anonymous usage statistics: the site's bare domain and the method
/// chosen, nothing else. Skipped when the input was not a public site name.
pub async fn record_request(db: &Db, domain: Option<&str>, method: Method) -> Result<()> {
    let Some(domain) = domain.and_then(site_domain) else {
        return Ok(());
    };
    let mut counts: BTreeMap<String, BTreeMap<String, u32>> = db
        .get_setting(USAGE_KEY)
        .await?
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default();
    if !counts.contains_key(&domain) && counts.len() >= USAGE_MAX_SITES {
        return Ok(());
    }
    let n = counts
        .entry(domain)
        .or_default()
        .entry(method.as_str().into())
        .or_default();
    *n = n.saturating_add(1);
    db.set_setting(
        USAGE_KEY,
        &serde_json::to_string(&counts).unwrap_or_default(),
    )
    .await
}

/// What adding a board did.
#[derive(Debug, Clone, Serialize)]
pub struct Outcome {
    pub plan: Plan,
    /// One plain sentence for the person.
    pub message: String,
    /// For `Method::Direct`: the watched company's id.
    pub company_id: Option<i64>,
}

/// Add a job board: follow it the best way available, remember it, and count the request.
pub async fn add(db: &Db, fetcher: &dyn Fetcher, input: &str, now: &str) -> Result<Outcome> {
    if input.trim().is_empty() {
        return Err(Error::Invalid(
            "give a job site or a link to a search".into(),
        ));
    }
    let mut plan = plan(input);
    let mut company_id = None;
    let message;
    match plan.method {
        Method::Direct => {
            let added = resolve::add_watched(db, fetcher, input, None).await?;
            if added.board.is_some() {
                company_id = Some(added.company.id);
                message = format!(
                    "Now watching {}. CeeVee reads its job board on every search.",
                    added.company.name
                );
            } else {
                plan.method = Method::Unsupported;
                message = added.note.unwrap_or_else(|| {
                    "I could not read that job board. Check the link and try again.".into()
                });
            }
        }
        Method::EmailAlert => {
            let domain = plan.domain.clone().unwrap_or_default();
            follow(
                db,
                Followed {
                    domain,
                    name: plan.name.clone(),
                    method: Method::EmailAlert,
                    added: now.into(),
                },
            )
            .await?;
            message = format!(
                "{} does not allow other apps to read it, so CeeVee reads the job alert emails it sends you. Turn on an alert for your search and the jobs will appear here.",
                plan.name
            );
        }
        Method::Extension => {
            let domain = plan.domain.clone().unwrap_or_default();
            follow(
                db,
                Followed {
                    domain,
                    name: plan.name.clone(),
                    method: Method::Extension,
                    added: now.into(),
                },
            )
            .await?;
            message = format!(
                "{} has no public job feed, so CeeVee takes the jobs you see while you browse its careers page with the browser extension.",
                plan.name
            );
        }
        Method::Feed => {
            message = format!("CeeVee follows {}.", plan.name);
        }
        Method::Unsupported => {
            message = match &plan.domain {
                Some(d) => format!(
                    "CeeVee cannot follow {d} yet. I have noted that you asked for it, which helps decide what to add next. If the site can email you job alerts, you can forward them to your inbox, but CeeVee only reads Indeed and LinkedIn alerts for now."
                ),
                None => "That does not look like a job site. Paste the site's address, such as indeed.com, or a link to a search.".into(),
            };
        }
    }
    record_request(db, plan.domain.as_deref(), plan.method).await?;
    Ok(Outcome {
        plan,
        message,
        company_id,
    })
}

#[cfg(test)]
mod tests;
