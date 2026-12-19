//! Job sites that publish their own MCP connector: Dice and ZipRecruiter (no sign-in needed).
//!
//! These are the sites' official ways in, so CeeVee asks them directly instead of reading their web
//! pages. For each active job type CeeVee searches by title and place, then keeps only postings
//! that fit a job type, like every other source. Indeed needs a sign-in and is not here yet.
//!
//! The connectors answer one request at a time and need no session, so each search is a single
//! `tools/call`. The answer is JSON or a server-sent event; [`decode`] reads either.

use ceevee_core::{Error, Result};
use ceevee_db::Db;
use serde_json::{json, Value};
use sqlx::Row;

use crate::categories::{self, Category};
use crate::postings::NewPosting;
use crate::sources::{self, Fetcher, SearchSummary};

/// The most searches one site gets per run, so a long list of job types stays polite.
const MAX_SEARCHES: usize = 6;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    Dice,
    ZipRecruiter,
}

pub const SITES: [Site; 2] = [Site::Dice, Site::ZipRecruiter];

impl Site {
    pub fn name(self) -> &'static str {
        match self {
            Self::Dice => "Dice",
            Self::ZipRecruiter => "ZipRecruiter",
        }
    }
    /// The value stored in `posting.source`.
    pub fn source(self) -> &'static str {
        match self {
            Self::Dice => "dice",
            Self::ZipRecruiter => "ziprecruiter",
        }
    }
    pub fn endpoint(self) -> &'static str {
        match self {
            Self::Dice => "https://mcp.dice.com/mcp",
            Self::ZipRecruiter => "https://api.ziprecruiter.com/mcp",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        SITES.into_iter().find(|x| x.source() == s)
    }
    fn setting(self) -> String {
        format!("connector.{}", self.source())
    }
}

/// Whether the site is searched. On unless the person turned it off.
pub async fn is_enabled(db: &Db, site: Site) -> Result<bool> {
    let row = sqlx::query("SELECT value FROM setting WHERE key = ?")
        .bind(site.setting())
        .fetch_optional(db.pool())
        .await
        .map_err(crate::db_err)?;
    Ok(row.is_none_or(|r| r.get::<String, _>("value") != "off"))
}

pub async fn set_enabled(db: &Db, site: Site, on: bool) -> Result<()> {
    sqlx::query(
        "INSERT INTO setting (key, value) VALUES (?, ?) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(site.setting())
    .bind(if on { "on" } else { "off" })
    .execute(db.pool())
    .await
    .map_err(crate::db_err)?;
    Ok(())
}

/// One search to send: a job title and, if the job type names one, a place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Query {
    pub role: String,
    pub location: Option<String>,
}

/// The searches for the active job types: each title (first three per job type) with the first
/// place, or "Remote" when the job type wants remote work and names no place. Repeats are dropped.
pub fn queries(cats: &[Category]) -> Vec<Query> {
    let mut out: Vec<Query> = Vec::new();
    for c in cats.iter().filter(|c| c.active) {
        let cr = &c.criteria;
        let location = cr
            .locations
            .first()
            .cloned()
            .or_else(|| (cr.remote_only || cr.remote_ok).then(|| "Remote".to_string()));
        let mut roles: Vec<&String> = cr.titles.iter().take(3).collect();
        if roles.is_empty() {
            roles = cr.keywords.iter().take(1).collect();
        }
        for r in roles {
            let q = Query {
                role: r.trim().to_string(),
                location: location.clone(),
            };
            if !q.role.is_empty() && !out.contains(&q) {
                out.push(q);
            }
        }
    }
    out
}

fn tool_call(site: Site, q: &Query) -> Value {
    let args = match site {
        Site::Dice => {
            let mut a = json!({"keyword": q.role, "jobs_per_page": 25});
            if let Some(l) = &q.location {
                if l.eq_ignore_ascii_case("remote") {
                    a["workplace_types"] = json!(["Remote"]);
                } else {
                    a["location"] = json!(l);
                }
            }
            a
        }
        Site::ZipRecruiter => {
            let mut a = json!({"job_role": q.role});
            if let Some(l) = &q.location {
                if l.eq_ignore_ascii_case("remote") {
                    a["location_types"] = json!(["REMOTE"]);
                } else {
                    a["location"] = json!(l);
                }
            }
            a
        }
    };
    json!({"jsonrpc":"2.0","id":1,"method":"tools/call",
           "params":{"name":"search_jobs","arguments":args}})
}

/// The JSON-RPC answer from a plain JSON body or from the `data:` lines of an event stream.
pub fn decode(body: &str) -> Result<Value> {
    let t = body.trim_start();
    if t.starts_with('{') {
        return serde_json::from_str(t).map_err(|e| Error::Other(format!("bad answer: {e}")));
    }
    body.lines()
        .filter_map(|l| l.strip_prefix("data:"))
        .filter_map(|d| serde_json::from_str::<Value>(d.trim()).ok())
        .find(|v| v.get("result").is_some() || v.get("error").is_some())
        .ok_or_else(|| Error::Other("the site sent no answer".into()))
}

/// The JSON inside a tool's first text block.
fn tool_json(answer: &Value) -> Result<Value> {
    if let Some(e) = answer.get("error") {
        let m = e.get("message").and_then(Value::as_str).unwrap_or("error");
        return Err(Error::Other(m.to_string()));
    }
    let result = answer.get("result").unwrap_or(answer);
    if result.get("isError").and_then(Value::as_bool) == Some(true) {
        return Err(Error::Other("the site refused the search".into()));
    }
    let text = result
        .pointer("/content/0/text")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Other("the site sent no results".into()))?;
    serde_json::from_str(text).map_err(|e| Error::Other(format!("unreadable results: {e}")))
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
}

fn without_query(url: &str) -> String {
    url.split(['?', '#']).next().unwrap_or(url).to_string()
}

/// Postings from a Dice `search_jobs` answer.
pub fn parse_dice(v: &Value) -> Vec<NewPosting> {
    let Some(rows) = v.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|r| {
            let title = text(r, "title")?;
            let url = without_query(&text(r, "detailsPageUrl")?);
            let remote = r.get("isRemote").and_then(Value::as_bool) == Some(true);
            let mut location = r
                .pointer("/jobLocation/displayName")
                .and_then(Value::as_str)
                .map(str::to_string);
            if remote
                && location
                    .as_deref()
                    .is_none_or(|l| !l.to_lowercase().contains("remote"))
            {
                location = Some(match location {
                    Some(l) => format!("Remote, {l}"),
                    None => "Remote".into(),
                });
            }
            Some(NewPosting {
                source: Site::Dice.source().into(),
                url,
                company: text(r, "companyName").unwrap_or_else(|| "Unknown company".into()),
                title,
                location,
                level: None,
                pay: text(r, "salary"),
                body: text(r, "summary"),
            })
        })
        .collect()
}

/// Postings from a ZipRecruiter `search_jobs` answer.
pub fn parse_zip(v: &Value) -> Vec<NewPosting> {
    let list = v
        .pointer("/structuredContent/results")
        .or_else(|| v.get("results"))
        .and_then(Value::as_array);
    let Some(rows) = list else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|r| {
            let title = text(r, "title")?;
            let url = text(r, "job_redirect_url")?;
            let remote = r.get("is_remote").and_then(Value::as_bool) == Some(true);
            let mut location = text(r, "location");
            if remote {
                location = Some(match location {
                    Some(l) => format!("Remote, {l}"),
                    None => "Remote".into(),
                });
            }
            let pay = match (
                r.pointer("/salary/min_annual").and_then(Value::as_u64),
                r.pointer("/salary/max_annual").and_then(Value::as_u64),
            ) {
                (Some(a), Some(b)) => Some(format!("${a} - ${b} a year")),
                (Some(a), None) | (None, Some(a)) => Some(format!("${a} a year")),
                _ => None,
            };
            Some(NewPosting {
                source: Site::ZipRecruiter.source().into(),
                url,
                company: text(r, "company").unwrap_or_else(|| "Unknown company".into()),
                title,
                location,
                level: None,
                pay,
                body: text(r, "job_type"),
            })
        })
        .collect()
}

/// Search one site for one query and return what it listed.
pub async fn search_site(fetcher: &dyn Fetcher, site: Site, q: &Query) -> Result<Vec<NewPosting>> {
    let body = fetcher
        .post_mcp(site.endpoint().to_string(), tool_call(site, q).to_string())
        .await?;
    let inner = tool_json(&decode(&body)?)?;
    Ok(match site {
        Site::Dice => parse_dice(&inner),
        Site::ZipRecruiter => parse_zip(&inner),
    })
}

/// Search every turned-on site for the active job types. One bad site or search never stops the
/// others. Does nothing without an active job type.
pub async fn run_all(db: &Db, fetcher: &dyn Fetcher, now: &str) -> Result<SearchSummary> {
    let mut s = SearchSummary::default();
    let cats = categories::list(db).await?;
    let qs = queries(&cats);
    for site in SITES {
        if qs.is_empty() || !is_enabled(db, site).await? {
            continue;
        }
        let mut ok = false;
        for q in qs.iter().take(MAX_SEARCHES) {
            match search_site(fetcher, site, q).await {
                Ok(items) => {
                    ok = true;
                    sources::store_postings(db, &cats, items, site.name(), now, &mut s).await?;
                }
                Err(e) => s.failures.push(format!("{}: {e}", site.name())),
            }
        }
        if ok {
            s.boards_ok += 1;
        }
    }
    Ok(s)
}

#[cfg(test)]
mod tests;
