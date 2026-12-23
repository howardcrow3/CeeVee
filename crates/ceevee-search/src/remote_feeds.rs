//! Open job feeds: Remote OK, We Work Remotely, Himalayas and USAJOBS.
//!
//! These sites publish their listings openly (JSON or RSS) for apps like CeeVee on one condition:
//! credit them and link back. CeeVee does both. Every posting keeps the address of its page on the
//! site it came from (never a rewritten apply link), and its source reads "Remote OK job board" and
//! so on wherever jobs are listed.
//!
//! USAJOBS is different in one way: its API needs a key the terms forbid sharing, so the key stays on
//! turtlebox.studio. A scheduled job there reads USAJOBS and publishes one trimmed file (the public
//! job data the terms let anyone republish); CeeVee reads that file. Each job links to its official
//! announcement and is credited to USAJOBS, with the date the data was retrieved.
//!
//! Like every source, a job is kept only if it fits one of the person's job types. The feeds are
//! read at most once per search run, and only while the site is turned on.

use ceevee_core::{Error, Result};
use ceevee_db::Db;
use serde_json::Value;
use sqlx::Row;

use crate::categories;
use crate::postings::NewPosting;
use crate::sources::{self, html_to_text, Fetcher, SearchSummary};
use crate::xml;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Feed {
    RemoteOk,
    WeWorkRemotely,
    Himalayas,
    UsaJobs,
}

pub const FEEDS: [Feed; 4] = [
    Feed::RemoteOk,
    Feed::WeWorkRemotely,
    Feed::Himalayas,
    Feed::UsaJobs,
];

/// Pages of 20 read from Himalayas per run (its newest jobs first).
const HIMALAYAS_PAGES: usize = 10;

impl Feed {
    pub fn name(self) -> &'static str {
        match self {
            Self::RemoteOk => "Remote OK",
            Self::WeWorkRemotely => "We Work Remotely",
            Self::Himalayas => "Himalayas",
            Self::UsaJobs => "USAJOBS",
        }
    }
    /// The value stored in `posting.source`.
    pub fn source(self) -> &'static str {
        match self {
            Self::RemoteOk => "remoteok",
            Self::WeWorkRemotely => "weworkremotely",
            Self::Himalayas => "himalayas",
            Self::UsaJobs => "usajobs",
        }
    }
    /// How the source reads in the jobs list: the credit each site asks for.
    pub fn credit(self) -> &'static str {
        match self {
            Self::RemoteOk => "Remote OK job board",
            Self::WeWorkRemotely => "We Work Remotely job board",
            Self::Himalayas => "Himalayas job board",
            Self::UsaJobs => "USAJOBS (usajobs.gov)",
        }
    }
    fn url(self) -> &'static str {
        match self {
            Self::RemoteOk => "https://remoteok.com/api",
            Self::WeWorkRemotely => "https://weworkremotely.com/remote-jobs.rss",
            Self::Himalayas => "https://himalayas.app/jobs/api?limit=20",
            // Published by turtlebox.studio from the USAJOBS API (see highturtle/usajobs).
            Self::UsaJobs => "https://dl.turtlebox.studio/feeds/usajobs.json",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        FEEDS.into_iter().find(|f| f.source() == s)
    }
    fn setting(self) -> String {
        format!("feed.{}", self.source())
    }
}

/// Whether the feed is searched. On unless the person turned it off.
pub async fn is_enabled(db: &Db, feed: Feed) -> Result<bool> {
    let row = sqlx::query("SELECT value FROM setting WHERE key = ?")
        .bind(feed.setting())
        .fetch_optional(db.pool())
        .await
        .map_err(crate::db_err)?;
    Ok(row.is_none_or(|r| r.get::<String, _>("value") != "off"))
}

pub async fn set_enabled(db: &Db, feed: Feed, on: bool) -> Result<()> {
    sqlx::query(
        "INSERT INTO setting (key, value) VALUES (?, ?) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(feed.setting())
    .bind(if on { "on" } else { "off" })
    .execute(db.pool())
    .await
    .map_err(crate::db_err)?;
    Ok(())
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// A pay range such as `$90,000 - $120,000`, from two numbers (zero or missing means unknown).
fn pay_range(min: Option<u64>, max: Option<u64>, currency: Option<&str>) -> Option<String> {
    let sym = match currency {
        None | Some("USD") => "$",
        Some(other) => return pay_with_code(min, max, other),
    };
    let f = |n: u64| format!("{sym}{}", group(n));
    match (min.filter(|n| *n > 0), max.filter(|n| *n > 0)) {
        (Some(a), Some(b)) if a != b => Some(format!("{} - {}", f(a), f(b))),
        (Some(a), _) | (None, Some(a)) => Some(f(a)),
        _ => None,
    }
}

fn pay_with_code(min: Option<u64>, max: Option<u64>, code: &str) -> Option<String> {
    let (a, b) = (min.filter(|n| *n > 0), max.filter(|n| *n > 0));
    match (a, b) {
        (Some(a), Some(b)) if a != b => Some(format!("{} - {} {code}", group(a), group(b))),
        (Some(a), _) | (None, Some(a)) => Some(format!("{} {code}", group(a))),
        _ => None,
    }
}

fn group(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// Remote OK's answer: a list whose first entry is the site's terms, then one entry per job.
pub fn parse_remoteok(body: &str) -> Result<Vec<NewPosting>> {
    let v: Value =
        serde_json::from_str(body).map_err(|e| Error::Invalid(format!("Remote OK feed: {e}")))?;
    let list = v
        .as_array()
        .ok_or_else(|| Error::Invalid("Remote OK feed is not a list".into()))?;
    let mut out = Vec::new();
    for j in list {
        // The page address is the link back to Remote OK, so it is kept as the job's address.
        let (Some(title), Some(company), Some(url)) =
            (text(j, "position"), text(j, "company"), text(j, "url"))
        else {
            continue;
        };
        out.push(NewPosting {
            source: Feed::RemoteOk.source().into(),
            url,
            company,
            title,
            location: Some(text(j, "location").unwrap_or_else(|| "Remote".into())),
            pay: pay_range(
                j.get("salary_min").and_then(Value::as_u64),
                j.get("salary_max").and_then(Value::as_u64),
                None,
            ),
            body: text(j, "description").map(|d| html_to_text(&d)),
            ..NewPosting::default()
        });
    }
    Ok(out)
}

/// We Work Remotely's RSS: titles read `Company: Job title`.
pub fn parse_weworkremotely(xml_text: &str) -> Result<Vec<NewPosting>> {
    if !xml_text.contains("<rss") {
        return Err(Error::Invalid(
            "We Work Remotely feed is not a job feed".into(),
        ));
    }
    let mut out = Vec::new();
    for item in xml::blocks(xml_text, "item") {
        let (Some(full), Some(url)) = (xml::text(item, "title"), xml::text(item, "guid")) else {
            continue;
        };
        let (company, title) = match full.split_once(": ") {
            Some((c, t)) if !c.trim().is_empty() && !t.trim().is_empty() => {
                (c.trim().to_string(), t.trim().to_string())
            }
            _ => ("We Work Remotely".to_string(), full),
        };
        out.push(NewPosting {
            source: Feed::WeWorkRemotely.source().into(),
            url,
            company,
            title,
            location: Some(xml::text(item, "region").unwrap_or_else(|| "Remote".into())),
            body: xml::text(item, "description").map(|d| html_to_text(&d)),
            ..NewPosting::default()
        });
    }
    Ok(out)
}

/// One page of Himalayas' answer. Returns the postings and the cursor for the next page.
pub fn parse_himalayas(body: &str) -> Result<(Vec<NewPosting>, Option<String>)> {
    let v: Value =
        serde_json::from_str(body).map_err(|e| Error::Invalid(format!("Himalayas feed: {e}")))?;
    let jobs = v
        .get("jobs")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Invalid("Himalayas feed has no jobs list".into()))?;
    let mut out = Vec::new();
    for j in jobs {
        let (Some(title), Some(company)) = (text(j, "title"), text(j, "companyName")) else {
            continue;
        };
        // The Himalayas page for the job is the link back, and where the person applies.
        let Some(url) = text(j, "applicationLink").or_else(|| text(j, "guid")) else {
            continue;
        };
        let places: Vec<String> = j
            .get("locationRestrictions")
            .and_then(Value::as_array)
            .map(|a| {
                a.iter()
                    .filter_map(|p| p.as_str().map(str::to_owned))
                    .collect()
            })
            .unwrap_or_default();
        let location = if places.is_empty() {
            "Remote".to_string()
        } else {
            format!("Remote ({})", places.join(", "))
        };
        out.push(NewPosting {
            source: Feed::Himalayas.source().into(),
            url,
            company,
            title,
            location: Some(location),
            pay: pay_range(
                j.get("minSalary").and_then(Value::as_u64),
                j.get("maxSalary").and_then(Value::as_u64),
                j.get("currency").and_then(Value::as_str),
            ),
            body: text(j, "description")
                .map(|d| html_to_text(&d))
                .or_else(|| text(j, "excerpt")),
            ..NewPosting::default()
        });
    }
    let next = text(&v, "nextCursor");
    Ok((out, next))
}

/// Turtlebox's USAJOBS file: `{ "retrieved": "...", "jobs": [ { id, title, org, dept, loc, url, apply,
/// pay_min, pay_max, pay_per, posted, closes, cats, schedule, summary } ] }`. Jobs whose closing date
/// is before `today` (a `YYYY-MM-DD` date) are dropped, since the file can be hours old.
pub fn parse_usajobs(body: &str, today: &str) -> Result<Vec<NewPosting>> {
    let v: Value =
        serde_json::from_str(body).map_err(|e| Error::Invalid(format!("USAJOBS feed: {e}")))?;
    let jobs = v
        .get("jobs")
        .and_then(Value::as_array)
        .ok_or_else(|| Error::Invalid("USAJOBS feed has no jobs list".into()))?;
    let retrieved = text(&v, "retrieved").map(|r| r.chars().take(10).collect::<String>());
    let mut out = Vec::new();
    for j in jobs {
        let (Some(title), Some(url)) = (text(j, "title"), text(j, "url")) else {
            continue;
        };
        // Only the official announcement is ever linked, never a rewritten address.
        // (The API sometimes writes the address with an explicit :443 port; it is the same address.)
        let url = url.replacen(
            "https://www.usajobs.gov:443/",
            "https://www.usajobs.gov/",
            1,
        );
        if !url.starts_with("https://www.usajobs.gov/") {
            continue;
        }
        let closes = text(j, "closes");
        if closes
            .as_deref()
            .is_some_and(|c| !today.is_empty() && c < today)
        {
            continue;
        }
        let org = text(j, "org");
        let dept = text(j, "dept");
        let company = org
            .clone()
            .or_else(|| dept.clone())
            .unwrap_or_else(|| "US federal government".into());
        let per = text(j, "pay_per").map(|p| p.to_lowercase());
        let pay = pay_range(
            j.get("pay_min").and_then(Value::as_f64).map(|n| n as u64),
            j.get("pay_max").and_then(Value::as_f64).map(|n| n as u64),
            None,
        )
        .map(|p| match per {
            Some(per) => format!("{p} {per}"),
            None => p,
        });
        let mut body = String::new();
        if let (Some(d), Some(o)) = (&dept, &org) {
            if d != o {
                body.push_str(&format!("{d}.\n\n"));
            }
        }
        if let Some(s) = text(j, "summary") {
            body.push_str(&s);
            body.push_str("\n\n");
        }
        if let Some(c) = &closes {
            body.push_str(&format!("Closes {c}. "));
        }
        body.push_str("Source: USAJOBS");
        if let Some(r) = &retrieved {
            body.push_str(&format!(", retrieved {r}"));
        }
        body.push_str(". Not operated or endorsed by OPM. Apply only as the announcement says.");
        out.push(NewPosting {
            source: Feed::UsaJobs.source().into(),
            url,
            company,
            title,
            location: text(j, "loc"),
            pay,
            body: Some(body),
            ..NewPosting::default()
        });
    }
    Ok(out)
}

/// Read one feed and return what it lists now.
pub async fn fetch_feed(fetcher: &dyn Fetcher, feed: Feed, today: &str) -> Result<Vec<NewPosting>> {
    match feed {
        Feed::RemoteOk => parse_remoteok(&fetcher.get(feed.url().into()).await?),
        Feed::WeWorkRemotely => parse_weworkremotely(&fetcher.get(feed.url().into()).await?),
        Feed::UsaJobs => parse_usajobs(&fetcher.get(feed.url().into()).await?, today),
        Feed::Himalayas => {
            let mut out = Vec::new();
            let mut url = feed.url().to_string();
            for _ in 0..HIMALAYAS_PAGES {
                let (items, next) = parse_himalayas(&fetcher.get(url.clone()).await?)?;
                let empty = items.is_empty();
                out.extend(items);
                match next.filter(|c| {
                    !empty
                        && c.chars()
                            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '-' | '_' | '='))
                }) {
                    Some(c) => url = format!("{}&cursor={c}", feed.url()),
                    None => break,
                }
            }
            Ok(out)
        }
    }
}

/// Read every turned-on feed and keep the postings that fit a job type. One bad feed never stops
/// the others. Does nothing without an active job type.
pub async fn run_all(db: &Db, fetcher: &dyn Fetcher, now: &str) -> Result<SearchSummary> {
    let mut s = SearchSummary::default();
    let cats = categories::list(db).await?;
    if !cats.iter().any(|c| c.active) {
        return Ok(s);
    }
    for feed in FEEDS {
        if !is_enabled(db, feed).await? {
            continue;
        }
        match fetch_feed(fetcher, feed, now.get(..10).unwrap_or_default()).await {
            Ok(items) => {
                s.boards_ok += 1;
                sources::store_postings(db, &cats, items, feed.name(), now, &mut s).await?;
            }
            Err(e) => s.failures.push(format!("{}: {e}", feed.name())),
        }
    }
    Ok(s)
}

#[cfg(test)]
mod tests;
