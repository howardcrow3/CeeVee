//! Job sources: public job-board feeds from Greenhouse and Lever.
//!
//! Parsing is pure so it can be tested on saved feeds. Fetching goes through the [`Fetcher`]
//! trait so tests never touch the network; [`HttpFetcher`] is the real one. Text from a feed is
//! written by someone else, so it is stored as data and never run as instructions.

use crate::{categories, postings};
use ceevee_core::{Error, Result};
use ceevee_db::Db;
use postings::{Ingest, NewPosting};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use std::future::Future;
use std::pin::Pin;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BoardKind {
    Greenhouse,
    /// Token is the name in `jobs.lever.co/<name>`, or `eu:<name>` for `jobs.eu.lever.co/<name>`.
    Lever,
    Ashby,
    /// Token is `tenant:N:site`, as in `tenant.wdN.myworkdayjobs.com/site`.
    Workday,
    /// Token is the company id in `jobs.smartrecruiters.com/<id>`.
    #[serde(rename = "smartrecruiters")]
    SmartRecruiters,
    /// Token is the account name in `apply.workable.com/<name>`.
    Workable,
    /// Token is the subdomain in `<name>.recruitee.com`.
    Recruitee,
    /// Token is the subdomain in `<name>.bamboohr.com`.
    Bamboohr,
    /// Token is the subdomain in `<name>.breezy.hr`.
    Breezy,
    /// Token is the subdomain in `<name>.pinpointhq.com`.
    Pinpoint,
    /// Token is the company name in `ats.rippling.com/<name>/jobs`.
    Rippling,
    /// Token is the subdomain in `<name>.teamtailor.com`; read from its public RSS feed.
    Teamtailor,
    /// Token is the subdomain in `<name>.jobs.personio.de`; read from its public XML feed.
    Personio,
    /// Token is the board name in `jobs.gem.com/<name>`; read from Gem's public job board API.
    Gem,
    /// Token is `host:site`, as in `host/hcmUI/CandidateExperience/en/sites/site`; read from Oracle
    /// Recruiting Cloud's public candidate-experience service.
    Oracle,
}

impl BoardKind {
    /// Every board system CeeVee reads.
    pub const ALL: [BoardKind; 15] = [
        Self::Greenhouse,
        Self::Lever,
        Self::Ashby,
        Self::Workday,
        Self::SmartRecruiters,
        Self::Workable,
        Self::Recruitee,
        Self::Bamboohr,
        Self::Breezy,
        Self::Pinpoint,
        Self::Rippling,
        Self::Teamtailor,
        Self::Personio,
        Self::Gem,
        Self::Oracle,
    ];
}

/// Starts the token of a Lever board on Lever's European servers.
pub const LEVER_EU: &str = "eu:";

/// One company's public board.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    pub kind: BoardKind,
    /// The board token in the board's URL, such as `acme`.
    pub token: String,
    /// The name to store the company under.
    pub company: String,
}

impl BoardKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Greenhouse => "greenhouse",
            Self::Lever => "lever",
            Self::Ashby => "ashby",
            Self::Workday => "workday",
            Self::SmartRecruiters => "smartrecruiters",
            Self::Workable => "workable",
            Self::Recruitee => "recruitee",
            Self::Bamboohr => "bamboohr",
            Self::Breezy => "breezy",
            Self::Pinpoint => "pinpoint",
            Self::Rippling => "rippling",
            Self::Teamtailor => "teamtailor",
            Self::Personio => "personio",
            Self::Gem => "gem",
            Self::Oracle => "oracle",
        }
    }
    pub fn parse(s: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.as_str() == s)
    }
}

impl Board {
    pub fn feed_url(&self) -> String {
        let t = &self.token;
        match self.kind {
            BoardKind::Greenhouse => {
                format!("https://boards-api.greenhouse.io/v1/boards/{t}/jobs?content=true")
            }
            BoardKind::Lever => match t.strip_prefix(LEVER_EU) {
                Some(t) => format!("https://api.eu.lever.co/v0/postings/{t}?mode=json"),
                None => format!("https://api.lever.co/v0/postings/{t}?mode=json"),
            },
            BoardKind::Ashby => format!("https://api.ashbyhq.com/posting-api/job-board/{t}"),
            BoardKind::Workday => match workday_parts(t) {
                Some((tenant, n, site)) => format!(
                    "https://{tenant}.wd{n}.myworkdayjobs.com/wday/cxs/{tenant}/{site}/jobs"
                ),
                None => String::new(),
            },
            BoardKind::SmartRecruiters => {
                format!("https://api.smartrecruiters.com/v1/companies/{t}/postings?limit=100")
            }
            BoardKind::Workable => {
                format!("https://apply.workable.com/api/v1/widget/accounts/{t}?details=true")
            }
            BoardKind::Recruitee => format!("https://{t}.recruitee.com/api/offers/"),
            BoardKind::Bamboohr => format!("https://{t}.bamboohr.com/careers/list"),
            BoardKind::Breezy => format!("https://{t}.breezy.hr/json"),
            BoardKind::Pinpoint => format!("https://{t}.pinpointhq.com/postings.json"),
            BoardKind::Rippling => {
                format!("https://api.rippling.com/platform/api/ats/v1/board/{t}/jobs")
            }
            BoardKind::Teamtailor => format!("https://{t}.teamtailor.com/jobs.rss"),
            BoardKind::Personio => format!("https://{t}.jobs.personio.de/xml"),
            BoardKind::Gem => format!("https://api.gem.com/job_board/v0/{t}/job_posts/"),
            BoardKind::Oracle => self.oracle_url(0),
        }
    }

    /// One page of an Oracle Recruiting Cloud board, or an empty address for a bad token.
    fn oracle_url(&self, offset: usize) -> String {
        match oracle_parts(&self.token) {
            Some((host, site)) => format!(
                "https://{host}/hcmRestApi/resources/latest/recruitingCEJobRequisitions\
                 ?onlyData=true&expand=requisitionList\
                 &finder=findReqs;siteNumber={site},limit={ORACLE_PAGE},offset={offset}"
            ),
            None => String::new(),
        }
    }

    /// The address of a job on an Oracle board, which is also where the person applies.
    pub fn oracle_job_url(&self, id: &str) -> Option<String> {
        let (host, site) = oracle_parts(&self.token)?;
        Some(format!(
            "https://{host}/hcmUI/CandidateExperience/en/sites/{site}/job/{id}"
        ))
    }
    fn source(&self) -> &'static str {
        self.kind.as_str()
    }

    /// The JSON body to send for one page of a Workday list. Other boards are read with a plain GET.
    pub fn page_body(&self, offset: usize) -> Option<String> {
        (self.kind == BoardKind::Workday).then(|| {
            format!(r#"{{"appliedFacets":{{}},"limit":{WORKDAY_PAGE},"offset":{offset},"searchText":""}}"#)
        })
    }
}

/// Jobs Workday gives per page, the most it allows.
const WORKDAY_PAGE: usize = 20;
/// Pages read per search, so one huge employer cannot stall it.
const WORKDAY_MAX_PAGES: usize = 10;

/// Jobs read per Oracle page, which its service allows up to 200.
const ORACLE_PAGE: usize = 100;
/// Pages read per search, so one huge employer cannot stall it.
const ORACLE_MAX_PAGES: usize = 10;

/// Split an Oracle token `host:site` into its parts, checking each is safe in a web address.
pub fn oracle_parts(token: &str) -> Option<(&str, &str)> {
    let (host, site) = token.split_once(':')?;
    let host_ok = host.ends_with(".oraclecloud.com")
        && host
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
    let site_ok = !site.is_empty()
        && site
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    (host_ok && site_ok).then_some((host, site))
}

/// Split a Workday token `tenant:N:site` into its parts, checking each is safe in a web address.
pub fn workday_parts(token: &str) -> Option<(&str, &str, &str)> {
    let mut it = token.split(':');
    let (tenant, n, site) = (it.next()?, it.next()?, it.next()?);
    let safe = |s: &str| {
        !s.is_empty()
            && s.chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    };
    let ok = it.next().is_none()
        && safe(tenant)
        && safe(site)
        && n.chars().all(|c| c.is_ascii_digit())
        && !n.is_empty();
    ok.then_some((tenant, n, site))
}

fn text(v: &Value, key: &str) -> Option<String> {
    v.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// Turn the HTML Greenhouse sends (entity-escaped) into plain text.
pub fn html_to_text(html: &str) -> String {
    let unescaped = html
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&");
    let mut out = String::with_capacity(unescaped.len());
    let mut in_tag = false;
    for c in unescaped.chars() {
        match c {
            '<' => {
                in_tag = true;
                out.push(' ');
            }
            '>' => in_tag = false,
            _ if !in_tag => out.push(c),
            _ => {}
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Read a board's JSON feed into postings. Entries without a title or link are skipped.
pub fn parse_feed(board: &Board, json: &str) -> Result<Vec<NewPosting>> {
    if matches!(board.kind, BoardKind::Teamtailor | BoardKind::Personio) {
        return parse_xml_feed(board, json);
    }
    let v: Value =
        serde_json::from_str(json).map_err(|e| Error::Invalid(format!("job feed: {e}")))?;
    let mut out = Vec::new();
    match board.kind {
        BoardKind::Greenhouse => {
            let jobs = v
                .get("jobs")
                .and_then(Value::as_array)
                .ok_or_else(|| Error::Invalid("Greenhouse feed has no jobs list".into()))?;
            for j in jobs {
                let (Some(title), Some(url)) = (text(j, "title"), text(j, "absolute_url")) else {
                    continue;
                };
                out.push(NewPosting {
                    source: board.source().into(),
                    url,
                    company: board.company.clone(),
                    title,
                    location: j.get("location").and_then(|l| text(l, "name")),
                    body: text(j, "content").map(|c| html_to_text(&c)),
                    ..NewPosting::default()
                });
            }
        }
        BoardKind::Lever => {
            let jobs = v
                .as_array()
                .ok_or_else(|| Error::Invalid("Lever feed is not a list".into()))?;
            for j in jobs {
                let (Some(title), Some(url)) = (text(j, "text"), text(j, "hostedUrl")) else {
                    continue;
                };
                out.push(NewPosting {
                    source: board.source().into(),
                    url,
                    company: board.company.clone(),
                    title,
                    location: j.get("categories").and_then(|c| text(c, "location")),
                    body: text(j, "descriptionPlain"),
                    ..NewPosting::default()
                });
            }
        }
        BoardKind::Ashby => {
            let jobs = v
                .get("jobs")
                .and_then(Value::as_array)
                .ok_or_else(|| Error::Invalid("Ashby feed has no jobs list".into()))?;
            for j in jobs {
                let (Some(title), Some(url)) = (text(j, "title"), text(j, "jobUrl")) else {
                    continue;
                };
                out.push(NewPosting {
                    source: board.source().into(),
                    url,
                    company: board.company.clone(),
                    title,
                    location: text(j, "location"),
                    body: text(j, "descriptionPlain"),
                    ..NewPosting::default()
                });
            }
        }
        BoardKind::Workday => {
            let (tenant, n, site) = workday_parts(&board.token)
                .ok_or_else(|| Error::Invalid("Workday board name is not valid".into()))?;
            let jobs = v
                .get("jobPostings")
                .and_then(Value::as_array)
                .ok_or_else(|| Error::Invalid("Workday feed has no jobs list".into()))?;
            for j in jobs {
                let (Some(title), Some(path)) = (text(j, "title"), text(j, "externalPath")) else {
                    continue;
                };
                out.push(NewPosting {
                    source: board.source().into(),
                    url: format!("https://{tenant}.wd{n}.myworkdayjobs.com/en-US/{site}{path}"),
                    company: board.company.clone(),
                    title,
                    location: text(j, "locationsText"),
                    ..NewPosting::default()
                });
            }
        }
        BoardKind::SmartRecruiters => {
            let jobs = v
                .get("content")
                .and_then(Value::as_array)
                .ok_or_else(|| Error::Invalid("SmartRecruiters feed has no jobs list".into()))?;
            for j in jobs {
                let (Some(title), Some(id)) = (text(j, "name"), text(j, "id")) else {
                    continue;
                };
                let loc = j.get("location");
                let place: Vec<String> = ["city", "region", "country"]
                    .iter()
                    .filter_map(|k| loc.and_then(|l| text(l, k)))
                    .collect();
                out.push(NewPosting {
                    source: board.source().into(),
                    url: format!("https://jobs.smartrecruiters.com/{}/{id}", board.token),
                    company: board.company.clone(),
                    title,
                    location: (!place.is_empty()).then(|| place.join(", ")),
                    ..NewPosting::default()
                });
            }
        }
        BoardKind::Workable => {
            let jobs = v
                .get("jobs")
                .and_then(Value::as_array)
                .ok_or_else(|| Error::Invalid("Workable feed has no jobs list".into()))?;
            for j in jobs {
                let (Some(title), Some(url)) = (
                    text(j, "title"),
                    text(j, "url").or_else(|| text(j, "shortlink")),
                ) else {
                    continue;
                };
                let place: Vec<String> = ["city", "state", "country"]
                    .iter()
                    .filter_map(|k| text(j, k))
                    .collect();
                out.push(NewPosting {
                    source: board.source().into(),
                    url,
                    company: board.company.clone(),
                    title,
                    location: (!place.is_empty()).then(|| place.join(", ")),
                    body: text(j, "description").map(|d| html_to_text(&d)),
                    ..NewPosting::default()
                });
            }
        }
        BoardKind::Recruitee => {
            let jobs = v
                .get("offers")
                .and_then(Value::as_array)
                .ok_or_else(|| Error::Invalid("Recruitee feed has no jobs list".into()))?;
            for j in jobs {
                let (Some(title), Some(url)) = (text(j, "title"), text(j, "careers_url")) else {
                    continue;
                };
                out.push(NewPosting {
                    source: board.source().into(),
                    url,
                    company: board.company.clone(),
                    title,
                    location: text(j, "location"),
                    body: text(j, "description").map(|d| html_to_text(&d)),
                    ..NewPosting::default()
                });
            }
        }
        BoardKind::Bamboohr => {
            let jobs = v
                .get("result")
                .and_then(Value::as_array)
                .ok_or_else(|| Error::Invalid("BambooHR feed has no jobs list".into()))?;
            for j in jobs {
                let Some(title) = text(j, "jobOpeningName") else {
                    continue;
                };
                let id = match j.get("id") {
                    Some(Value::String(s)) => s.clone(),
                    Some(Value::Number(n)) => n.to_string(),
                    _ => continue,
                };
                let loc = j.get("location");
                let place: Vec<String> = ["city", "state"]
                    .iter()
                    .filter_map(|k| loc.and_then(|l| text(l, k)))
                    .collect();
                out.push(NewPosting {
                    source: board.source().into(),
                    url: format!("https://{}.bamboohr.com/careers/{id}", board.token),
                    company: board.company.clone(),
                    title,
                    location: (!place.is_empty()).then(|| place.join(", ")),
                    ..NewPosting::default()
                });
            }
        }
        BoardKind::Breezy => {
            let jobs = v
                .as_array()
                .ok_or_else(|| Error::Invalid("Breezy feed is not a list".into()))?;
            for j in jobs {
                let (Some(title), Some(url)) = (text(j, "name"), text(j, "url")) else {
                    continue;
                };
                out.push(NewPosting {
                    source: board.source().into(),
                    url,
                    company: board.company.clone(),
                    title,
                    location: j.get("location").and_then(|l| text(l, "name")),
                    ..NewPosting::default()
                });
            }
        }
        BoardKind::Pinpoint => {
            let jobs = v
                .get("data")
                .and_then(Value::as_array)
                .ok_or_else(|| Error::Invalid("Pinpoint feed has no jobs list".into()))?;
            for j in jobs {
                let (Some(title), Some(url)) = (text(j, "title"), text(j, "url")) else {
                    continue;
                };
                out.push(NewPosting {
                    source: board.source().into(),
                    url,
                    company: board.company.clone(),
                    title,
                    location: j.get("location").and_then(|l| text(l, "name")),
                    body: text(j, "description").map(|d| html_to_text(&d)),
                    ..NewPosting::default()
                });
            }
        }
        // Read by `parse_xml_feed` before the JSON is looked at.
        BoardKind::Teamtailor | BoardKind::Personio => {}
        BoardKind::Gem => {
            let jobs = v
                .as_array()
                .ok_or_else(|| Error::Invalid("Gem feed is not a list".into()))?;
            for j in jobs {
                let (Some(title), Some(url)) = (text(j, "title"), text(j, "absolute_url")) else {
                    continue;
                };
                out.push(NewPosting {
                    source: board.source().into(),
                    url,
                    company: board.company.clone(),
                    title,
                    location: j.get("location").and_then(|l| text(l, "name")),
                    body: text(j, "content_plain"),
                    ..NewPosting::default()
                });
            }
        }
        BoardKind::Oracle => {
            let page = v
                .get("items")
                .and_then(Value::as_array)
                .and_then(|i| i.first())
                .ok_or_else(|| Error::Invalid("Oracle feed has no jobs list".into()))?;
            let jobs = page
                .get("requisitionList")
                .and_then(Value::as_array)
                .ok_or_else(|| Error::Invalid("Oracle feed has no jobs list".into()))?;
            for j in jobs {
                let (Some(title), Some(id)) = (text(j, "Title"), text(j, "Id")) else {
                    continue;
                };
                let Some(url) = board.oracle_job_url(&id) else {
                    return Err(Error::Invalid("Oracle board name is not valid".into()));
                };
                out.push(NewPosting {
                    source: board.source().into(),
                    url,
                    company: board.company.clone(),
                    title,
                    location: text(j, "PrimaryLocation"),
                    body: text(j, "ShortDescriptionStr"),
                    ..NewPosting::default()
                });
            }
        }
        BoardKind::Rippling => {
            let jobs = v
                .as_array()
                .ok_or_else(|| Error::Invalid("Rippling feed is not a list".into()))?;
            // One entry per place for the same job: keep one posting and join the places.
            for j in jobs {
                let (Some(title), Some(url)) = (text(j, "name"), text(j, "url")) else {
                    continue;
                };
                let place = j.get("workLocation").and_then(|l| text(l, "label"));
                if let Some(prev) = out.iter_mut().find(|p: &&mut NewPosting| p.url == url) {
                    if let (Some(more), Some(have)) = (place, prev.location.as_mut()) {
                        if !have.split("; ").any(|h| h == more) {
                            have.push_str("; ");
                            have.push_str(&more);
                        }
                    }
                    continue;
                }
                out.push(NewPosting {
                    source: board.source().into(),
                    url,
                    company: board.company.clone(),
                    title,
                    location: place,
                    ..NewPosting::default()
                });
            }
        }
    }
    Ok(out)
}

/// Read the XML feeds: Teamtailor's RSS and Personio's position list.
fn parse_xml_feed(board: &Board, xml: &str) -> Result<Vec<NewPosting>> {
    use crate::xml;
    let mut out = Vec::new();
    match board.kind {
        BoardKind::Teamtailor => {
            if !xml.contains("<rss") {
                return Err(Error::Invalid("Teamtailor feed is not a job feed".into()));
            }
            for item in xml::blocks(xml, "item") {
                let (Some(title), Some(url)) = (xml::text(item, "title"), xml::text(item, "link"))
                else {
                    continue;
                };
                let place = xml::blocks(item, "tt:location")
                    .into_iter()
                    .next()
                    .map(|l| {
                        ["tt:city", "tt:country"]
                            .iter()
                            .filter_map(|t| xml::text(l, t))
                            .collect::<Vec<_>>()
                            .join(", ")
                    });
                out.push(NewPosting {
                    source: board.source().into(),
                    url,
                    company: board.company.clone(),
                    title,
                    location: place.filter(|p| !p.is_empty()),
                    body: xml::text(item, "description").map(|d| html_to_text(&d)),
                    ..NewPosting::default()
                });
            }
        }
        _ => {
            if !xml.contains("<workzag-jobs") {
                return Err(Error::Invalid("Personio feed is not a job feed".into()));
            }
            for p in xml::blocks(xml, "position") {
                let (Some(title), Some(id)) = (xml::text(p, "name"), xml::text(p, "id")) else {
                    continue;
                };
                let desc: Vec<String> = xml::blocks(p, "jobDescription")
                    .into_iter()
                    .filter_map(|d| xml::text(d, "value"))
                    .map(|v| html_to_text(&v))
                    .collect();
                out.push(NewPosting {
                    source: board.source().into(),
                    url: xml::text(p, "applyUrl")
                        .map(|u| u.trim_end_matches('/').to_string())
                        .unwrap_or_else(|| {
                            format!("https://{}.jobs.personio.de/job/{id}", board.token)
                        }),
                    company: board.company.clone(),
                    title,
                    location: xml::text(p, "office"),
                    body: (!desc.is_empty()).then(|| desc.join("\n\n")),
                    ..NewPosting::default()
                });
            }
        }
    }
    Ok(out)
}

/// Whether a feed that parsed is really that company's board. SmartRecruiters answers an empty
/// list for any name, so an empty answer proves nothing there.
pub fn looks_real(board: &Board, json: &str) -> bool {
    if board.kind != BoardKind::SmartRecruiters {
        return true;
    }
    serde_json::from_str::<Value>(json)
        .ok()
        .and_then(|v| v.get("totalFound").and_then(Value::as_u64))
        .is_some_and(|n| n > 0)
}

/// Read the first page of a board and say whether it is a real, readable job board.
pub async fn confirm_board(fetcher: &dyn Fetcher, board: &Board) -> bool {
    match fetch_page(fetcher, board, 0).await {
        Ok(body) => parse_feed(board, &body).is_ok() && looks_real(board, &body),
        Err(_) => false,
    }
}

pub type FetchFuture = Pin<Box<dyn Future<Output = Result<String>> + Send>>;

/// A page and the address it finally came from, after any redirects.
pub type PageFuture = Pin<Box<dyn Future<Output = Result<(String, String)>> + Send>>;

/// What a page check saw: the status the site answered (0 when nothing answered), where the
/// request ended up after redirects, and the start of the body.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Probe {
    pub status: u16,
    pub final_url: String,
    pub body: String,
}

pub type ProbeFuture = Pin<Box<dyn Future<Output = Probe> + Send>>;

pub trait Fetcher: Send + Sync {
    fn get(&self, url: String) -> FetchFuture;
    /// Open a page and report what happened without treating a 404 as an error. The default reads
    /// the page with `get_page` and takes the status out of its error message.
    fn probe(&self, url: String) -> ProbeFuture {
        let page = self.get_page(url.clone());
        Box::pin(async move {
            match page.await {
                Ok((end, body)) => Probe {
                    status: 200,
                    final_url: end,
                    body,
                },
                Err(e) => {
                    let msg = e.to_string();
                    let status = msg
                        .split("answered ")
                        .nth(1)
                        .and_then(|r| r.split_whitespace().next())
                        .and_then(|n| n.parse().ok())
                        .unwrap_or(0);
                    Probe {
                        status,
                        final_url: url,
                        body: String::new(),
                    }
                }
            }
        })
    }
    /// Read a web page and report where it ended up, since a careers link often redirects to the
    /// real board. Fetchers that cannot follow redirects report the address they were given.
    fn get_page(&self, url: String) -> PageFuture {
        let body = self.get(url.clone());
        Box::pin(async move { Ok((url, body.await?)) })
    }
    /// Send a JSON body and return the answer. Only Workday boards need this.
    fn post_json(&self, url: String, _body: String) -> FetchFuture {
        Box::pin(async move { Err(Error::Other(format!("{url}: posting is not supported"))) })
    }
    /// The access token for a connector the person signed in to, if any.
    fn bearer_for(&self, _endpoint: &str) -> Option<String> {
        None
    }
    /// Send one MCP request (JSON-RPC) to a job site's connector. The answer is plain JSON or a
    /// server-sent event stream; the caller reads either.
    fn post_mcp(&self, url: String, _body: String, _bearer: Option<String>) -> FetchFuture {
        Box::pin(async move { Err(Error::Other(format!("{url}: connectors are not supported"))) })
    }
}

/// Read one page of a board: a GET for most boards, a POST for Workday.
pub async fn fetch_page(fetcher: &dyn Fetcher, board: &Board, offset: usize) -> Result<String> {
    match board.page_body(offset) {
        Some(body) => fetcher.post_json(board.feed_url(), body).await,
        None => fetcher.get(board.feed_url()).await,
    }
}

/// Read a whole board: one request, or for Workday a few pages joined into one list.
pub async fn fetch_board(fetcher: &dyn Fetcher, board: &Board) -> Result<Vec<NewPosting>> {
    if board.kind == BoardKind::Oracle {
        let mut out = Vec::new();
        for page in 0..ORACLE_MAX_PAGES {
            let body = fetcher.get(board.oracle_url(page * ORACLE_PAGE)).await?;
            let items = parse_feed(board, &body)?;
            let more = serde_json::from_str::<Value>(&body)
                .ok()
                .and_then(|v| v.get("hasMore").and_then(Value::as_bool))
                .unwrap_or(false);
            let got = items.len();
            out.extend(items);
            if got == 0 || !more {
                break;
            }
        }
        return Ok(out);
    }
    if board.kind != BoardKind::Workday {
        return parse_feed(board, &fetcher.get(board.feed_url()).await?);
    }
    let mut out = Vec::new();
    for page in 0..WORKDAY_MAX_PAGES {
        let body = fetch_page(fetcher, board, page * WORKDAY_PAGE).await?;
        let items = parse_feed(board, &body)?;
        let total = serde_json::from_str::<Value>(&body)
            .ok()
            .and_then(|v| v.get("total").and_then(Value::as_u64))
            .unwrap_or(0) as usize;
        let got = items.len();
        out.extend(items);
        if got == 0 || (page + 1) * WORKDAY_PAGE >= total {
            break;
        }
    }
    Ok(out)
}

/// The most a job feed may send. Real feeds are well under this; a runaway one is cut off.
const MAX_BODY: usize = 20 * 1024 * 1024;

/// The most a company web page may send. Home pages are far smaller than job feeds.
const MAX_PAGE: usize = 3 * 1024 * 1024;

/// The response text, failing instead of buffering more than `max` bytes.
async fn read_capped(
    mut res: reqwest::Response,
    max: usize,
) -> std::result::Result<String, String> {
    if res.content_length().is_some_and(|n| n > max as u64) {
        return Err("the answer is too large".into());
    }
    let mut body: Vec<u8> = Vec::new();
    while let Some(chunk) = res.chunk().await.map_err(|e| e.to_string())? {
        if body.len() + chunk.len() > max {
            return Err("the answer is too large".into());
        }
        body.extend_from_slice(&chunk);
    }
    Ok(String::from_utf8_lossy(&body).into_owned())
}

/// Fetches over HTTPS with a short timeout.
pub struct HttpFetcher {
    client: reqwest::Client,
    /// Access tokens for connectors the person signed in to, by connector address.
    bearers: Vec<(String, String)>,
}

impl HttpFetcher {
    pub fn new() -> Result<Self> {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .user_agent("CeeVee job search")
            .default_headers(reqwest::header::HeaderMap::from_iter([(
                reqwest::header::ACCEPT,
                reqwest::header::HeaderValue::from_static(
                    "application/json, text/html;q=0.9, */*;q=0.8",
                ),
            )]))
            .build()
            .map_err(|e| Error::Other(e.to_string()))?;
        Ok(Self {
            client,
            bearers: Vec::new(),
        })
    }

    /// Use this access token for the connector at `endpoint`.
    pub fn with_bearer(mut self, endpoint: &str, token: &str) -> Self {
        self.bearers.push((endpoint.to_string(), token.to_string()));
        self
    }
}

impl Fetcher for HttpFetcher {
    fn probe(&self, url: String) -> ProbeFuture {
        let client = self.client.clone();
        Box::pin(async move {
            let Ok(res) = client.get(&url).send().await else {
                return Probe {
                    status: 0,
                    final_url: url,
                    body: String::new(),
                };
            };
            let status = res.status().as_u16();
            let final_url = res.url().to_string();
            let body = read_capped(res, MAX_PAGE).await.unwrap_or_default();
            Probe {
                status,
                final_url,
                body,
            }
        })
    }

    fn get_page(&self, url: String) -> PageFuture {
        let client = self.client.clone();
        Box::pin(async move {
            let res = client
                .get(&url)
                .send()
                .await
                .map_err(|e| Error::Other(format!("fetching {url}: {e}")))?;
            if !res.status().is_success() {
                return Err(Error::Other(format!("{url} answered {}", res.status())));
            }
            let end = res.url().to_string();
            let body = read_capped(res, MAX_PAGE)
                .await
                .map_err(|e| Error::Other(format!("reading {url}: {e}")))?;
            Ok((end, body))
        })
    }

    fn post_json(&self, url: String, body: String) -> FetchFuture {
        let client = self.client.clone();
        Box::pin(async move {
            let res = client
                .post(&url)
                .header("Content-Type", "application/json")
                .header("Accept", "application/json")
                .body(body)
                .send()
                .await
                .map_err(|e| Error::Other(format!("fetching {url}: {e}")))?;
            if !res.status().is_success() {
                return Err(Error::Other(format!("{url} answered {}", res.status())));
            }
            read_capped(res, MAX_BODY)
                .await
                .map_err(|e| Error::Other(format!("reading {url}: {e}")))
        })
    }

    fn bearer_for(&self, endpoint: &str) -> Option<String> {
        self.bearers
            .iter()
            .find(|(e, _)| e == endpoint)
            .map(|(_, t)| t.clone())
    }

    fn post_mcp(&self, url: String, body: String, bearer: Option<String>) -> FetchFuture {
        let client = self.client.clone();
        Box::pin(async move {
            let mut req = client
                .post(&url)
                .header("Content-Type", "application/json")
                .header("Accept", "application/json, text/event-stream")
                .body(body);
            if let Some(t) = bearer {
                req = req.bearer_auth(t);
            }
            let res = req
                .send()
                .await
                .map_err(|e| Error::Other(format!("fetching {url}: {e}")))?;
            if !res.status().is_success() {
                return Err(Error::Other(format!("{url} answered {}", res.status())));
            }
            read_capped(res, MAX_BODY)
                .await
                .map_err(|e| Error::Other(format!("reading {url}: {e}")))
        })
    }

    fn get(&self, url: String) -> FetchFuture {
        let client = self.client.clone();
        Box::pin(async move {
            let res = client
                .get(&url)
                .send()
                .await
                .map_err(|e| Error::Other(format!("fetching {url}: {e}")))?;
            if !res.status().is_success() {
                return Err(Error::Other(format!("{url} answered {}", res.status())));
            }
            read_capped(res, MAX_BODY)
                .await
                .map_err(|e| Error::Other(format!("reading {url}: {e}")))
        })
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SearchSummary {
    pub boards_ok: u32,
    pub new: u32,
    pub duplicates: u32,
    pub blocked: u32,
    /// Postings left out because they fit none of the person's job types.
    pub filtered: u32,
    /// One line per board that could not be read, so the user can see what failed.
    pub failures: Vec<String>,
}

/// Read every board, store new postings and score them against the active categories. One bad
/// board never stops the others.
pub async fn run(
    db: &Db,
    fetcher: &dyn Fetcher,
    boards: &[Board],
    now: &str,
) -> Result<SearchSummary> {
    let mut s = SearchSummary::default();
    // A posting must fit at least one active job type to be kept; the rest is noise.
    let cats = categories::list(db).await?;
    for b in boards {
        let parsed = fetch_board(fetcher, b).await;
        let items = match parsed {
            Ok(i) => i,
            Err(e) => {
                s.failures.push(format!("{}: {e}", b.company));
                continue;
            }
        };
        s.boards_ok += 1;
        store_postings(db, &cats, items, &b.company, now, &mut s).await?;
    }
    Ok(s)
}

/// Keep the postings that fit a job type and store the new ones. `label` names the source in
/// failure lines.
pub(crate) async fn store_postings(
    db: &Db,
    cats: &[categories::Category],
    items: Vec<NewPosting>,
    label: &str,
    now: &str,
    s: &mut SearchSummary,
) -> Result<()> {
    for p in items {
        if !categories::fits_any(
            cats,
            &p.title,
            p.location.as_deref(),
            p.pay.as_deref(),
            p.body.as_deref(),
        ) {
            s.filtered += 1;
            continue;
        }
        match postings::ingest(db, &p, now).await {
            Ok(Ingest::New(id)) => {
                s.new += 1;
                categories::score_posting(db, id).await?;
            }
            Ok(Ingest::Duplicate(_)) => s.duplicates += 1,
            Ok(Ingest::Blocked) => s.blocked += 1,
            Err(e) => s.failures.push(format!("{label}: {e}")),
        }
    }
    Ok(())
}

/// The current time as ISO-8601 UTC, such as `2026-11-13T09:46:00Z`.
pub fn now_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    iso_from_secs(secs)
}

pub(crate) fn iso_from_secs(secs: u64) -> String {
    let (days, rem) = (secs / 86_400, secs % 86_400);
    // Civil date from days since 1970-01-01 (Howard Hinnant's algorithm).
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

const BOARDS_KEY: &str = "search.boards";

/// The boards the user chose to watch, from the settings table.
pub async fn load_boards(db: &Db) -> Result<Vec<Board>> {
    let row = sqlx::query("SELECT value FROM setting WHERE key = ?")
        .bind(BOARDS_KEY)
        .fetch_optional(db.pool())
        .await
        .map_err(crate::db_err)?;
    match row {
        None => Ok(Vec::new()),
        Some(r) => serde_json::from_str(&r.get::<String, _>("value"))
            .map_err(|e| Error::Invalid(format!("saved boards: {e}"))),
    }
}

/// Save the watched boards. A board needs a token and a company name; tokens may hold only
/// letters, digits, dashes and underscores so they cannot change the feed URL.
pub async fn save_boards(db: &Db, boards: &[Board]) -> Result<()> {
    for b in boards {
        let ok = !b.token.is_empty()
            && b.token
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
        if !ok || b.company.trim().is_empty() {
            return Err(Error::Invalid(format!(
                "board \"{}\" needs a company name and a token of letters, digits and dashes",
                b.company
            )));
        }
    }
    let json = serde_json::to_string(boards).map_err(|e| Error::Other(e.to_string()))?;
    sqlx::query(
        "INSERT INTO setting (key, value) VALUES (?, ?) \
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
    )
    .bind(BOARDS_KEY)
    .bind(json)
    .execute(db.pool())
    .await
    .map_err(crate::db_err)?;
    Ok(())
}

#[cfg(test)]
mod tests;
