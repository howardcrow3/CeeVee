//! Reading one job posting from a link the person pasted.
//!
//! Most postings carry their facts as structured data (`JobPosting` JSON-LD) or have a public
//! API (Greenhouse, Lever). Those are read with plain rules. When a page has neither, the caller
//! passes the page text to the local model. Nothing here talks to a model.

use ceevee_core::{Error, Result};
use serde_json::Value;
use url::Url;

/// The most a page may be. A job page is a few hundred kilobytes at most.
const MAX_PAGE: usize = 5 * 1024 * 1024;
/// The most page text kept, so a long page cannot flood the model.
pub const MAX_TEXT: usize = 20_000;

/// What was learned about a posting. Every field may be missing.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Facts {
    pub title: Option<String>,
    pub company: Option<String>,
    pub location: Option<String>,
    pub pay: Option<String>,
    /// The posting's text, tags removed.
    pub body: String,
    /// `true` when the title and company came from structured data or an API, so no model is needed.
    pub structured: bool,
}

impl Facts {
    /// A posting needs at least a title and a company to be stored.
    pub fn complete(&self) -> bool {
        self.title.is_some() && self.company.is_some()
    }
}

/// Accept only a public web address: `http` or `https`, with a host that is not this computer or
/// a private network.
pub fn validate_url(raw: &str) -> Result<Url> {
    let bad = || Error::Invalid("That does not look like a link to a job posting.".into());
    let u = Url::parse(raw.trim()).map_err(|_| bad())?;
    if !matches!(u.scheme(), "http" | "https") {
        return Err(bad());
    }
    match u.host() {
        None => return Err(bad()),
        Some(url::Host::Domain(d)) => {
            let d = d.to_ascii_lowercase();
            if d == "localhost"
                || d.ends_with(".localhost")
                || d.ends_with(".local")
                || !d.contains('.')
            {
                return Err(bad());
            }
        }
        Some(url::Host::Ipv4(ip)) => {
            if ip.is_private() || ip.is_loopback() || ip.is_link_local() || ip.is_unspecified() {
                return Err(bad());
            }
        }
        Some(url::Host::Ipv6(ip)) => {
            if ip.is_loopback() || ip.is_unspecified() {
                return Err(bad());
            }
        }
    }
    let mut u = u;
    u.set_fragment(None);
    Ok(u)
}

/// The first link in a message, if there is one.
pub fn first_link(text: &str) -> Option<String> {
    text.split_whitespace()
        .find(|w| w.starts_with("http://") || w.starts_with("https://"))
        .map(|w| {
            w.trim_end_matches(|c: char| ".,;:!?)>\"'".contains(c))
                .to_string()
        })
}

/// A public API address that returns this posting as JSON, for the systems that have one.
pub fn api_url(u: &Url) -> Option<(Api, String)> {
    let host = u.host_str()?.to_ascii_lowercase();
    let seg: Vec<&str> = u.path_segments()?.filter(|s| !s.is_empty()).collect();
    // European boards answer on the same public API.
    let greenhouse = matches!(
        host.as_str(),
        "boards.greenhouse.io"
            | "job-boards.greenhouse.io"
            | "boards.eu.greenhouse.io"
            | "job-boards.eu.greenhouse.io"
    );
    if greenhouse && seg.len() >= 3 && seg[1] == "jobs" {
        return Some((
            Api::Greenhouse,
            format!(
                "https://boards-api.greenhouse.io/v1/boards/{}/jobs/{}",
                seg[0], seg[2]
            ),
        ));
    }
    let lever = match host.as_str() {
        "jobs.lever.co" => Some("api.lever.co"),
        "jobs.eu.lever.co" => Some("api.eu.lever.co"),
        _ => None,
    };
    if let Some(api) = lever.filter(|_| seg.len() >= 2) {
        return Some((
            Api::Lever,
            format!("https://{api}/v0/postings/{}/{}", seg[0], seg[1]),
        ));
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Api {
    Greenhouse,
    Lever,
}

/// Read a posting from its API answer.
pub fn parse_api(api: Api, json: &str, board: &str) -> Facts {
    let Ok(v) = serde_json::from_str::<Value>(json) else {
        return Facts::default();
    };
    let s = |k: &str| {
        v.get(k)
            .and_then(Value::as_str)
            .map(clean)
            .filter(|x| !x.is_empty())
    };
    match api {
        Api::Greenhouse => Facts {
            title: s("title"),
            company: s("company_name").or_else(|| Some(nice_name(board))),
            location: v
                .pointer("/location/name")
                .and_then(Value::as_str)
                .map(clean)
                .filter(|x| !x.is_empty()),
            pay: None,
            body: text_of_html(&decode(s("content").as_deref().unwrap_or(""))),
            structured: true,
        },
        Api::Lever => Facts {
            title: s("text"),
            company: Some(nice_name(board)),
            location: v
                .pointer("/categories/location")
                .and_then(Value::as_str)
                .map(clean)
                .filter(|x| !x.is_empty()),
            pay: None,
            body: s("descriptionPlain").unwrap_or_default(),
            structured: true,
        },
    }
}

/// "acme-corp" -> "Acme Corp", for boards whose answer does not name the company.
fn nice_name(token: &str) -> String {
    token
        .split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next().map_or_else(String::new, |f| {
                f.to_uppercase().collect::<String>() + c.as_str()
            })
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Read a posting out of a web page.
pub fn parse_html(html: &str) -> Facts {
    let mut facts = Facts::default();
    for block in json_ld_blocks(html) {
        if let Some(job) = find_job_posting(&block) {
            facts = from_job_posting(job);
            break;
        }
    }
    facts.structured = facts.complete();
    let text = text_of_html(html);
    if facts.body.trim().is_empty() {
        facts.body = text;
    }
    if facts.title.is_none() {
        facts.title = meta(html, "og:title")
            .or_else(|| tag_text(html, "title"))
            .map(|t| clean(&t))
            .filter(|t| !t.is_empty());
    }
    if facts.company.is_none() {
        facts.company = meta(html, "og:site_name")
            .map(|t| clean(&t))
            .filter(|t| !t.is_empty());
    }
    facts
}

fn find_job_posting(v: &Value) -> Option<&Value> {
    match v {
        Value::Array(a) => a.iter().find_map(find_job_posting),
        Value::Object(o) => {
            let is_job = match o.get("@type") {
                Some(Value::String(t)) => t == "JobPosting",
                Some(Value::Array(a)) => a.iter().any(|t| t.as_str() == Some("JobPosting")),
                _ => false,
            };
            if is_job {
                Some(v)
            } else {
                o.get("@graph").and_then(find_job_posting)
            }
        }
        _ => None,
    }
}

fn from_job_posting(job: &Value) -> Facts {
    let str_of = |v: Option<&Value>| {
        v.and_then(Value::as_str)
            .map(clean)
            .filter(|s| !s.is_empty())
    };
    let company = match job.get("hiringOrganization") {
        Some(Value::String(s)) => Some(clean(s)),
        Some(o) => str_of(o.get("name")),
        None => None,
    }
    .filter(|s| !s.is_empty());
    let loc = |l: &Value| -> Option<String> {
        let a = l.get("address")?;
        if let Some(s) = a.as_str() {
            return Some(clean(s));
        }
        let parts: Vec<String> = ["addressLocality", "addressRegion", "addressCountry"]
            .iter()
            .filter_map(|k| {
                let v = a.get(*k)?;
                v.as_str()
                    .map(clean)
                    .or_else(|| v.get("name").and_then(Value::as_str).map(clean))
            })
            .filter(|s| !s.is_empty())
            .collect();
        (!parts.is_empty()).then(|| parts.join(", "))
    };
    let mut location = match job.get("jobLocation") {
        Some(Value::Array(a)) => {
            let all: Vec<String> = a.iter().filter_map(loc).collect();
            (!all.is_empty()).then(|| all.join("; "))
        }
        Some(l) => loc(l),
        None => None,
    };
    if location.is_none()
        && job.get("jobLocationType").and_then(Value::as_str) == Some("TELECOMMUTE")
    {
        location = Some("Remote".into());
    }
    Facts {
        title: str_of(job.get("title")),
        company,
        location,
        pay: pay_of(job.get("baseSalary")),
        body: job
            .get("description")
            .and_then(Value::as_str)
            .map(|d| text_of_html(&decode(d)))
            .unwrap_or_default(),
        structured: false,
    }
}

fn pay_of(v: Option<&Value>) -> Option<String> {
    let v = v?;
    let value = v.get("value")?;
    let cur = v.get("currency").and_then(Value::as_str).unwrap_or("USD");
    let unit = value
        .get("unitText")
        .and_then(Value::as_str)
        .unwrap_or("YEAR")
        .to_lowercase();
    let num = |k: &str| {
        value.get(k).and_then(|n| {
            n.as_f64()
                .or_else(|| n.as_str().and_then(|s| s.parse().ok()))
        })
    };
    let fmt = |n: f64| format!("{}", n.round() as i64);
    let range = match (num("minValue"), num("maxValue"), num("value")) {
        (Some(a), Some(b), _) => format!("{}-{}", fmt(a), fmt(b)),
        (Some(a), None, _) | (None, Some(a), _) | (None, None, Some(a)) => fmt(a),
        _ => return None,
    };
    Some(format!("{range} {cur} per {unit}"))
}

/// The contents of every `<script type="application/ld+json">`, parsed.
fn json_ld_blocks(html: &str) -> Vec<Value> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(i) = lower[at..].find("<script") {
        let start = at + i;
        let Some(open_end) = lower[start..].find('>') else {
            break;
        };
        let head = &lower[start..start + open_end];
        let body_start = start + open_end + 1;
        let Some(close) = lower[body_start..].find("</script") else {
            break;
        };
        if head.contains("ld+json") {
            if let Ok(v) =
                serde_json::from_str::<Value>(html[body_start..body_start + close].trim())
            {
                out.push(v);
            }
        }
        at = body_start + close;
    }
    out
}

fn meta(html: &str, property: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let mut at = 0;
    while let Some(i) = lower[at..].find("<meta") {
        let start = at + i;
        let end = start + lower[start..].find('>')?;
        let tag = &html[start..end];
        let ltag = &lower[start..end];
        if ltag.contains(&format!("\"{property}\"")) || ltag.contains(&format!("'{property}'")) {
            if let Some(c) = attr(tag, "content") {
                return Some(decode(&c));
            }
        }
        at = end;
    }
    None
}

fn attr(tag: &str, name: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    let i = lower.find(&format!("{name}="))? + name.len() + 1;
    let rest = &tag[i..];
    let q = rest.chars().next()?;
    if q == '"' || q == '\'' {
        let end = rest[1..].find(q)?;
        Some(rest[1..1 + end].to_string())
    } else {
        Some(rest.split([' ', '>']).next()?.to_string())
    }
}

fn tag_text(html: &str, tag: &str) -> Option<String> {
    let lower = html.to_ascii_lowercase();
    let s = lower.find(&format!("<{tag}"))?;
    let open = s + lower[s..].find('>')? + 1;
    let close = open + lower[open..].find(&format!("</{tag}"))?;
    Some(decode(&html[open..close]))
}

/// The visible text of a page: scripts, styles and tags removed, blocks on their own lines.
pub fn text_of_html(html: &str) -> String {
    let lower = html.to_ascii_lowercase();
    let mut out = String::with_capacity(html.len() / 2);
    let mut i = 0;
    let bytes = html.as_bytes();
    while i < bytes.len() {
        if bytes[i] == b'<' {
            let skip_to = ["script", "style", "noscript"].iter().find_map(|t| {
                lower[i..]
                    .starts_with(&format!("<{t}"))
                    .then(|| lower[i..].find(&format!("</{t}")).map(|j| i + j))
            });
            if let Some(found) = skip_to {
                let from = found.unwrap_or(bytes.len());
                i = html[from..].find('>').map_or(bytes.len(), |j| from + j + 1);
                continue;
            }
            let end = html[i..].find('>').map_or(bytes.len(), |j| i + j + 1);
            let name: String = lower[i + 1..end.saturating_sub(1).max(i + 1)]
                .trim_start_matches('/')
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            if matches!(
                name.as_str(),
                "p" | "br" | "div" | "li" | "h1" | "h2" | "h3" | "h4" | "tr" | "ul" | "section"
            ) {
                out.push('\n');
            } else {
                out.push(' ');
            }
            i = end;
        } else {
            let next = html[i..].find('<').map_or(bytes.len(), |j| i + j);
            out.push_str(&html[i..next]);
            i = next;
        }
    }
    let decoded = decode(&out);
    let mut lines: Vec<String> = decoded
        .lines()
        .map(|l| l.split_whitespace().collect::<Vec<_>>().join(" "))
        .filter(|l| !l.is_empty())
        .collect();
    lines.dedup();
    let mut text = lines.join("\n");
    if text.chars().count() > MAX_TEXT {
        text = text.chars().take(MAX_TEXT).collect();
    }
    text
}

fn clean(s: &str) -> String {
    decode(s).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Replace the common HTML entities.
pub fn decode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        out.push_str(&rest[..i]);
        let after = &rest[i + 1..];
        let Some(semi) = after.find(';').filter(|&j| j <= 8) else {
            out.push('&');
            rest = after;
            continue;
        };
        let ent = &after[..semi];
        let ch = match ent {
            "amp" => Some('&'),
            "lt" => Some('<'),
            "gt" => Some('>'),
            "quot" => Some('"'),
            "apos" => Some('\''),
            "nbsp" => Some(' '),
            "ndash" => Some('\u{2013}'),
            "mdash" => Some('\u{2014}'),
            _ => ent.strip_prefix('#').and_then(|n| {
                n.strip_prefix(['x', 'X'])
                    .map_or_else(|| n.parse().ok(), |h| u32::from_str_radix(h, 16).ok())
                    .and_then(char::from_u32)
            }),
        };
        match ch {
            Some(c) => {
                out.push(c);
                rest = &after[semi + 1..];
            }
            None => {
                out.push('&');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Download a page over HTTPS (or HTTP) with a short timeout and a size cap. Returns the final
/// address after redirects and the body.
pub async fn fetch(url: &Url) -> Result<(Url, String)> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(20))
        .user_agent("Mozilla/5.0 (compatible; CeeVee job search)")
        .build()
        .map_err(|e| Error::Other(e.to_string()))?;
    let fail = |why: &str| Error::Other(format!("CeeVee could not open that link ({why})."));
    let mut res = client
        .get(url.clone())
        .send()
        .await
        .map_err(|_| fail("no answer"))?;
    if !res.status().is_success() {
        return Err(fail(&format!(
            "the site answered {}",
            res.status().as_u16()
        )));
    }
    let final_url = res.url().clone();
    let mut body: Vec<u8> = Vec::new();
    while let Some(chunk) = res
        .chunk()
        .await
        .map_err(|_| fail("the page stopped loading"))?
    {
        if body.len() + chunk.len() > MAX_PAGE {
            return Err(fail("the page is too large"));
        }
        body.extend_from_slice(&chunk);
    }
    Ok((final_url, String::from_utf8_lossy(&body).into_owned()))
}

/// Read a posting from a link: the site's API when it has one, else the page itself.
pub async fn read(url: &Url) -> Result<(Url, Facts)> {
    if let Some((api, api_url)) = api_url(url) {
        if let Ok(api_u) = Url::parse(&api_url) {
            if let Ok((_, json)) = fetch(&api_u).await {
                let board = url.path_segments().and_then(|mut s| s.next()).unwrap_or("");
                let facts = parse_api(api, &json, board);
                if facts.complete() {
                    return Ok((url.clone(), facts));
                }
            }
        }
    }
    let (final_url, html) = fetch(url).await?;
    Ok((final_url, parse_html(&html)))
}

/// What storing a posting from a link did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Added {
    pub id: i64,
    /// The job was already known, so nothing new was stored.
    pub duplicate: bool,
}

/// Store a posting the person added by hand and keep it (state "saved"), so it never sits among
/// the new finds. A job already known by its link, or by company and title, is reused.
pub async fn add(db: &ceevee_db::Db, url: &str, f: &Facts, now: &str) -> Result<Added> {
    use crate::postings::{self, Ingest, NewPosting, State};
    let want = |v: &Option<String>, what: &str| {
        v.as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .ok_or_else(|| Error::Invalid(format!("Add the {what} before saving this job.")))
    };
    let posting = NewPosting {
        source: "manual".into(),
        url: url.to_string(),
        company: want(&f.company, "company")?,
        title: want(&f.title, "job title")?,
        location: f.location.clone().filter(|s| !s.trim().is_empty()),
        level: None,
        pay: f.pay.clone().filter(|s| !s.trim().is_empty()),
        body: Some(f.body.clone()).filter(|b| !b.trim().is_empty()),
    };
    let (id, duplicate) = match postings::ingest(db, &posting, now).await? {
        Ingest::New(id) => (id, false),
        Ingest::Duplicate(id) => (id, true),
        Ingest::Blocked => {
            return Err(Error::Invalid(
                "You blocked that company, so CeeVee did not add this job. Unblock it on the Companies page first.".into(),
            ))
        }
    };
    postings::set_state(db, id, State::Saved).await?;
    Ok(Added { id, duplicate })
}

/// Whether a stored title looks wrong: empty, the "Role not stated in email" placeholder, or only
/// the company's name with a word after it ("Toptal Network").
pub fn weak_title(title: &str, company: &str) -> bool {
    let t = title.trim().to_lowercase();
    if t.is_empty() || t.starts_with("role not stated") {
        return true;
    }
    let c = company.trim().to_lowercase();
    !c.is_empty()
        && t.starts_with(&c)
        && t.split_whitespace().count() <= c.split_whitespace().count() + 1
}

/// Links in an email's text that could be the job, in order. Unsubscribe and preference links are
/// left out.
pub fn job_links(text: &str) -> Vec<Url> {
    let mut out: Vec<Url> = Vec::new();
    for w in text.split_whitespace() {
        let Some(i) = w.find("http") else { continue };
        let raw = w[i..].trim_end_matches(['.', ',', ')', '>', ']', '"', '\'', ';']);
        let low = raw.to_lowercase();
        if low.contains("unsubscribe") || low.contains("preferences") || low.contains("optout") {
            continue;
        }
        if let Ok(u) = validate_url(raw) {
            if !out.contains(&u) {
                out.push(u);
            }
        }
    }
    out
}

/// Whether a page title is really a login or error page.
fn junk_title(t: &str) -> bool {
    let t = t.to_lowercase();
    [
        "sign in",
        "log in",
        "login",
        "just a moment",
        "access denied",
        "404",
        "not found",
        "403",
        "captcha",
    ]
    .iter()
    .any(|j| t.contains(j))
}

/// Whether a title is that of an information page about hiring, not of a job.
fn page_title(t: &str) -> bool {
    let t = t.to_lowercase();
    [
        "interview guide",
        "interview process",
        "interviewing at",
        "interview tips",
        "hiring process",
        "how we hire",
        "candidate guide",
        "frequently asked",
        "help center",
    ]
    .iter()
    .any(|p| t.contains(p))
}

/// Pick a better title from what a page said, or `None` when it says nothing better. An email
/// also links to guides and help pages ("Interview Guide"), so a page without structured job data
/// is trusted only when its title names a role.
pub fn better_title(f: &Facts, company: &str) -> Option<String> {
    let t = f.title.as_deref()?.trim();
    if t.is_empty() || weak_title(t, company) || junk_title(t) {
        return None;
    }
    (f.structured
        || (t.split_whitespace().count() <= 12
            && crate::relevance::names_a_role(t)
            && !page_title(t)))
    .then(|| t.to_string())
}

/// Try to replace a weak title on an email-found job with the title on the job link in the email.
/// Returns whether the title changed. Marks the job as checked either way.
pub async fn repair_title(db: &ceevee_db::Db, posting_id: i64) -> Result<bool> {
    let p = crate::postings::get(db, posting_id).await?;
    let company = match p.company_id {
        Some(c) => sqlx::query_scalar::<_, String>("SELECT name FROM company WHERE id = ?")
            .bind(c)
            .fetch_optional(db.pool())
            .await
            .map_err(|e| Error::Database(e.to_string()))?
            .unwrap_or_default(),
        None => String::new(),
    };
    let mut changed = false;
    if weak_title(&p.title, &company) {
        for u in job_links(p.body.as_deref().unwrap_or(""))
            .into_iter()
            .take(3)
        {
            let Ok((_, f)) = read(&u).await else { continue };
            if let Some(t) = better_title(&f, &company) {
                sqlx::query(
                    "UPDATE posting SET title = ?, location = COALESCE(location, ?), pay = COALESCE(pay, ?) WHERE id = ?",
                )
                .bind(&t)
                .bind(f.location.as_deref().filter(|s| !s.trim().is_empty()))
                .bind(f.pay.as_deref().filter(|s| !s.trim().is_empty()))
                .bind(posting_id)
                .execute(db.pool())
                .await
                .map_err(|e| Error::Database(e.to_string()))?;
                changed = true;
                break;
            }
        }
    }
    sqlx::query("UPDATE posting SET title_checked = 1 WHERE id = ?")
        .bind(posting_id)
        .execute(db.pool())
        .await
        .map_err(|e| Error::Database(e.to_string()))?;
    if changed {
        crate::categories::score_posting(db, posting_id).await?;
    }
    Ok(changed)
}

/// Put back the "Role not stated in email" placeholder where an information page's title was taken
/// for the job's. Only jobs whose email named no role are touched.
async fn clear_page_titles(db: &ceevee_db::Db) -> Result<()> {
    let err = |e: sqlx::Error| Error::Database(e.to_string());
    let rows: Vec<(i64, String)> = sqlx::query_as(
        "SELECT id, title FROM posting WHERE source = 'email' AND url LIKE 'email:%:rolenotstatedinemail'",
    )
    .fetch_all(db.pool())
    .await
    .map_err(err)?;
    for (id, title) in rows {
        // A title that names a role is a job, or was typed by the person.
        if page_title(&title) && !crate::relevance::names_a_role(&title) {
            sqlx::query("UPDATE posting SET title = 'Role not stated in email' WHERE id = ?")
                .bind(id)
                .execute(db.pool())
                .await
                .map_err(err)?;
        }
    }
    Ok(())
}

/// Check up to `limit` email-found jobs that have not been checked yet. Returns how many titles
/// were fixed.
pub async fn repair_email_titles(db: &ceevee_db::Db, limit: i64) -> Result<usize> {
    clear_page_titles(db).await?;
    let ids: Vec<i64> = sqlx::query_scalar(
        "SELECT id FROM posting WHERE source = 'email' AND state != 'dismissed' AND title_checked = 0 ORDER BY id DESC LIMIT ?",
    )
    .bind(limit)
    .fetch_all(db.pool())
    .await
    .map_err(|e| Error::Database(e.to_string()))?;
    let mut fixed = 0;
    for id in ids {
        if repair_title(db, id).await.unwrap_or(false) {
            fixed += 1;
        }
    }
    Ok(fixed)
}

#[cfg(test)]
mod tests;
