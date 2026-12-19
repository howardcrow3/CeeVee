//! Job sites that publish their own MCP connector: Dice and ZipRecruiter (no sign-in needed) and
//! Indeed (sign-in needed).
//!
//! These are the sites' official ways in, so CeeVee asks them directly instead of reading their web
//! pages. For each active job type CeeVee searches by title and place, then keeps only postings
//! that fit a job type, like every other source.
//!
//! A site that needs a sign-in is searched only once the person has signed in. The app keeps the
//! tokens in the keychain and gives the current access token to the fetcher
//! ([`HttpFetcher::with_bearer`](crate::sources::HttpFetcher::with_bearer)); this crate never
//! stores one.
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
    Indeed,
}

pub const SITES: [Site; 3] = [Site::Dice, Site::ZipRecruiter, Site::Indeed];

/// What a connector wants before it will search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Auth {
    None,
    /// The person signs in on the site's own page; CeeVee gets tokens, never the password.
    SignIn,
}

impl Site {
    pub fn name(self) -> &'static str {
        match self {
            Self::Dice => "Dice",
            Self::ZipRecruiter => "ZipRecruiter",
            Self::Indeed => "Indeed",
        }
    }
    pub fn auth(self) -> Auth {
        match self {
            Self::Indeed => Auth::SignIn,
            _ => Auth::None,
        }
    }
    /// The permissions CeeVee asks for when the person signs in. Only search and staying signed in:
    /// the profile and company scopes are not offered to apps that register themselves.
    pub fn scopes(self) -> &'static [&'static str] {
        match self {
            Self::Indeed => &["job_seeker.jobs.search", "offline_access"],
            _ => &[],
        }
    }
    /// The value stored in `posting.source`.
    pub fn source(self) -> &'static str {
        match self {
            Self::Dice => "dice",
            Self::ZipRecruiter => "ziprecruiter",
            Self::Indeed => "indeed",
        }
    }
    pub fn endpoint(self) -> &'static str {
        match self {
            Self::Dice => "https://mcp.dice.com/mcp",
            Self::ZipRecruiter => "https://api.ziprecruiter.com/mcp",
            Self::Indeed => "https://mcp.indeed.com/claude/mcp",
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
        // Indeed's search fields are read from its own tool list at search time; see `indeed_args`.
        Site::Indeed => json!({"query": q.role, "location": q.location}),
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

/// The search arguments for a site whose tool list says what it calls its fields: the field for
/// the job title or words, and the one for the place.
pub fn indeed_args(tool: &Value, q: &Query) -> Value {
    let props = tool
        .pointer("/inputSchema/properties")
        .and_then(Value::as_object);
    let pick = |words: &[&str]| -> Option<String> {
        props?
            .keys()
            .find(|k| words.iter().any(|w| k.to_lowercase().contains(w)))
            .cloned()
    };
    let mut a = serde_json::Map::new();
    let role_key = pick(&["query", "keyword", "title", "what", "search"]).unwrap_or("query".into());
    a.insert(role_key, json!(q.role));
    if let Some(l) = &q.location {
        let key = pick(&["location", "where", "city"]).unwrap_or("location".into());
        a.insert(key, json!(l));
    }
    Value::Object(a)
}

/// Postings from an answer whose shape is not known ahead of time: the first list of objects that
/// have a title, taking the link, company and place from the fields that look like them.
pub fn parse_generic(site: Site, v: &Value) -> Vec<NewPosting> {
    fn find_list(v: &Value) -> Option<&Vec<Value>> {
        match v {
            Value::Array(a)
                if a.iter()
                    .any(|x| x.get("title").or(x.get("jobTitle")).is_some()) =>
            {
                Some(a)
            }
            Value::Object(o) => o.values().find_map(find_list),
            Value::Array(a) => a.iter().find_map(find_list),
            _ => None,
        }
    }
    let first = |r: &Value, words: &[&str]| -> Option<String> {
        let o = r.as_object()?;
        o.iter()
            .find(|(k, x)| {
                let k = k.to_lowercase();
                words.iter().any(|w| k.contains(w))
                    && x.as_str().is_some_and(|s| !s.trim().is_empty())
            })
            .and_then(|(_, x)| x.as_str().map(|s| s.trim().to_string()))
    };
    let Some(rows) = find_list(v) else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|r| {
            let title = first(r, &["title"])?;
            let url = without_query(&first(r, &["url", "link"])?);
            Some(NewPosting {
                source: site.source().into(),
                url,
                company: first(r, &["company", "employer"])
                    .unwrap_or_else(|| "Unknown company".into()),
                title,
                location: first(r, &["location"]),
                level: None,
                pay: first(r, &["salary", "pay", "compensation"]),
                body: first(
                    r,
                    &["summary", "description Snippet", "snippet", "description"],
                ),
            })
        })
        .collect()
}

async fn rpc(fetcher: &dyn Fetcher, site: Site, body: Value) -> Result<Value> {
    let token = fetcher.bearer_for(site.endpoint());
    if site.auth() == Auth::SignIn && token.is_none() {
        return Err(Error::Other(format!("sign in to {} first", site.name())));
    }
    let text = fetcher
        .post_mcp(site.endpoint().to_string(), body.to_string(), token)
        .await
        .map_err(|e| {
            if e.to_string().contains("answered 401") {
                Error::Other(format!("sign in to {} again", site.name()))
            } else {
                e
            }
        })?;
    decode(&text)
}

/// Search one site for one query and return what it listed.
pub async fn search_site(fetcher: &dyn Fetcher, site: Site, q: &Query) -> Result<Vec<NewPosting>> {
    if site == Site::Indeed {
        let list = rpc(
            fetcher,
            site,
            json!({"jsonrpc":"2.0","id":1,"method":"tools/list"}),
        )
        .await?;
        let tool = list
            .pointer("/result/tools")
            .and_then(Value::as_array)
            .and_then(|t| t.iter().find(|x| x["name"] == "search_jobs"))
            .ok_or_else(|| Error::Other("Indeed has no job search".into()))?;
        let call = json!({"jsonrpc":"2.0","id":2,"method":"tools/call",
            "params":{"name":"search_jobs","arguments":indeed_args(tool, q)}});
        let inner = tool_json(&rpc(fetcher, site, call).await?)?;
        return Ok(parse_generic(site, &inner));
    }
    let answer = rpc(fetcher, site, tool_call(site, q)).await?;
    let inner = tool_json(&answer)?;
    Ok(match site {
        Site::Dice => parse_dice(&inner),
        _ => parse_zip(&inner),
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
        // A site that needs a sign-in is searched only after the person has signed in.
        if site.auth() == Auth::SignIn && fetcher.bearer_for(site.endpoint()).is_none() {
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
