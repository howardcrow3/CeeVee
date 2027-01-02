//! What a company says about itself on its own website, and where its press page is, for the
//! interview guide. It reads the home page and at most one page about the company. Pages are
//! plain text and never trusted: the caller checks what a model says about them.

use ceevee_core::Result;
use ceevee_db::Db;
use sqlx::Row;
use url::Url;

use crate::hiring::{attribute, links, open, same_site, Link};
use crate::link::{decode, text_of_html, validate_url};
use crate::resolve::site_of;
use crate::sources::Fetcher;

const HOME_CHARS: usize = 1_500;
const ABOUT_CHARS: usize = 3_000;
/// Addresses tried for the website, so that a company with none costs little time.
const SITES_TRIED: usize = 4;
/// A line with fewer words is a menu entry or a button.
const SENTENCE_WORDS: usize = 5;

/// The names pages about a company go by, best first.
const ABOUT: [&str; 11] = [
    "about us",
    "about",
    "who we are",
    "our company",
    "our story",
    "what we do",
    "about the company",
    "our mission",
    "company",
    "our business",
    "mission",
];
/// The names press pages go by, best first.
const PRESS: [&str; 14] = [
    "newsroom",
    "press",
    "press room",
    "press releases",
    "press center",
    "media center",
    "media room",
    "news and press",
    "news press",
    "press media",
    "press and media",
    "in the news",
    "company news",
    "news",
];
/// Where a press page usually is when the home page does not link to one.
const PRESS_PATHS: [&str; 3] = ["/press", "/newsroom", "/news"];

/// Where a company's website may be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Site {
    pub url: String,
    /// It is only a likely address for that name, so it may be another company's.
    pub guessed: bool,
}

/// What the company's website says.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// The home page.
    pub site: String,
    pub guessed: bool,
    pub home: String,
    /// The page about the company, with its text. Empty when there is none.
    pub about_url: String,
    pub about: String,
    /// Empty when none was found.
    pub press: String,
}

/// Where the website of a company may be, surest first: the address the person gave, its careers
/// page, addresses in the posting, the domains it writes from, then a guess from its name.
pub async fn sites(db: &Db, company: i64, name: &str, posting: &str) -> Result<Vec<Site>> {
    let row = sqlx::query("SELECT website, careers_url, email_domains FROM company WHERE id = ?")
        .bind(company)
        .fetch_optional(db.pool())
        .await
        .map_err(crate::db_err)?;
    let Some(row) = row else {
        return Ok(Vec::new());
    };
    if let Some(own) = row.get::<Option<String>, _>("website") {
        if let Ok(url) = validate_url(&own) {
            return Ok(vec![Site {
                url: url.into(),
                guessed: false,
            }]);
        }
    }
    let key = crate::companies::normalize_name(name).replace(' ', "");
    let domains: Vec<String> =
        serde_json::from_str(&row.get::<String, _>("email_domains")).unwrap_or_default();
    // A posting can name other sites too, such as a benefits provider, so its name must be in it.
    let in_posting = domains_in(posting)
        .into_iter()
        .filter(|d| key.len() >= 3 && d.replace('-', "").contains(&key));
    let known: Vec<String> = row
        .get::<Option<String>, _>("careers_url")
        .into_iter()
        .chain(in_posting)
        .chain(domains)
        .filter_map(|d| main_site(&d))
        .collect();
    let mut out: Vec<Site> = Vec::new();
    for url in known {
        if !out.iter().any(|s| s.url == url) {
            out.push(Site {
                url,
                guessed: false,
            });
        }
    }
    if key.len() >= 3 && key.chars().all(|c| c.is_ascii_alphanumeric()) {
        let url = format!("https://{key}.com/");
        if !out.iter().any(|s| s.url == url) {
            out.push(Site { url, guessed: true });
        }
    }
    Ok(out)
}

/// The main site of an address: `https://acme.com/` for `careers.acme.com/jobs`.
fn main_site(address: &str) -> Option<String> {
    let site = site_of(address)?;
    let host = site.trim_start_matches("https://");
    let host = ["careers.", "career.", "jobs.", "mail.", "email.", "hr."]
        .iter()
        .find_map(|p| host.strip_prefix(p).filter(|h| h.contains('.')))
        .unwrap_or(host);
    Some(format!("https://{host}/"))
}

/// Domains written in a text, in links or email addresses.
fn domains_in(text: &str) -> Vec<String> {
    text.split(|c: char| !(c.is_ascii_alphanumeric() || ".-".contains(c)))
        .map(|w| w.trim_matches(['.', '-']).to_ascii_lowercase())
        .filter(|w| {
            let end = w.rsplit('.').next().unwrap_or("");
            w.contains('.') && end.len() >= 2 && end.chars().all(|c| c.is_ascii_alphabetic())
        })
        .collect()
}

fn plain(s: &str) -> String {
    let mut words: Vec<String> = Vec::new();
    for w in s.to_lowercase().split(|c: char| !c.is_alphanumeric()) {
        if !w.is_empty() {
            words.push(w.to_string());
        }
    }
    words.join(" ")
}

/// The link that goes by the best of `names`, by its words or by the end of its address.
fn best<'a>(all: &'a [Link], names: &[&str]) -> Option<&'a Link> {
    let rank = |l: &Link| {
        let end = l.url.path().trim_end_matches('/').rsplit('/').next();
        let end = plain(end.unwrap_or("").trim_end_matches(".html"));
        let words = plain(&l.words);
        names.iter().position(|n| words == *n || end == *n)
    };
    all.iter()
        .filter_map(|l| rank(l).map(|r| (r, l)))
        .min_by_key(|(r, _)| *r)
        .map(|(_, l)| l)
}

/// The sentences of a page, without menus and buttons. Lines that are also in `seen` are the
/// parts every page of the site repeats.
fn sentences(html: &str, seen: &str, max: usize) -> String {
    let text = text_of_html(html);
    let seen = text_of_html(seen);
    let seen: Vec<&str> = seen.lines().collect();
    let lines: Vec<&str> = text
        .lines()
        .filter(|l| l.split_whitespace().count() >= SENTENCE_WORDS)
        // Leftover code is not a sentence.
        .filter(|l| !l.contains(['<', '>', '{']) && !seen.contains(l))
        .collect();
    lines.join("\n").chars().take(max).collect()
}

/// The short description a page gives of itself.
fn description(html: &str) -> String {
    for piece in html.split("<meta").skip(1) {
        let tag = piece.split('>').next().unwrap_or("");
        let name = attribute(tag, "name").or_else(|| attribute(tag, "property"));
        if matches!(name, Some("description" | "og:description")) {
            if let Some(c) = attribute(tag, "content") {
                let text = decode(c);
                if !text.trim().is_empty() {
                    return text.trim().to_string();
                }
            }
        }
    }
    String::new()
}

/// A usual address that really holds a press page, and not the home page in its place.
async fn usual_press(fetcher: &dyn Fetcher, home: &Url) -> Option<Url> {
    for path in PRESS_PATHS {
        let Ok(url) = home.join(path) else { continue };
        let Some((end, html)) = open(fetcher, &url).await else {
            continue;
        };
        let place = plain(&format!("{} {}", end.host_str().unwrap_or(""), end.path()));
        let named = ["press", "newsroom", "news", "media"];
        if same_site(&end, home)
            && place.split(' ').any(|w| named.contains(&w))
            && plain(&text_of_html(&html))
                .split(' ')
                .any(|w| named.contains(&w))
        {
            return Some(end);
        }
    }
    None
}

/// Read the first of these websites that answers. A guessed one must name the company.
pub async fn read(fetcher: &dyn Fetcher, sites: &[Site], name: &str) -> Option<Found> {
    let key = crate::companies::normalize_name(name);
    for s in sites.iter().take(SITES_TRIED) {
        let Ok(start) = validate_url(&s.url) else {
            continue;
        };
        let Some((home, html)) = open(fetcher, &start).await else {
            continue;
        };
        if s.guessed && !format!(" {} ", plain(&text_of_html(&html))).contains(&format!(" {key} "))
        {
            continue;
        }
        let all = links(&html, &home);
        let mut found = Found {
            site: home.to_string(),
            guessed: s.guessed,
            home: format!(
                "{}\n{}",
                description(&html),
                sentences(&html, "", HOME_CHARS)
            )
            .trim()
            .to_string(),
            ..Found::default()
        };
        // Menus made by a script have no links to read, so the usual address is tried then.
        let linked = best(&all, &ABOUT).map(|l| l.url.clone());
        if let Some(url) = linked.or_else(|| home.join("/about").ok()) {
            let page = open(fetcher, &url).await;
            if let Some((end, page)) = page.filter(|(end, _)| end.path() != home.path()) {
                let text = format!(
                    "{}\n{}",
                    description(&page),
                    sentences(&page, &html, ABOUT_CHARS)
                );
                if !text.trim().is_empty() {
                    found.about_url = end.into();
                    found.about = text.trim().to_string();
                }
            }
        }
        found.press = match best(&all, &PRESS) {
            Some(l) => l.url.to_string(),
            None => usual_press(fetcher, &home)
                .await
                .map(String::from)
                .unwrap_or_default(),
        };
        return Some(found);
    }
    None
}

#[cfg(test)]
mod tests;
