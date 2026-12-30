//! What a company says on its own website about how it hires, such as a "How we interview" page.
//! It starts at the company's careers page or website and follows at most one link there. Pages
//! are read as plain text and never trusted: the caller checks what a model says about them.

use url::Url;

use crate::link::{text_of_html, validate_url};
use crate::sources::Fetcher;

/// The most text kept, about what a model can read beside the emails and the posting.
const MAX_CHARS: usize = 4_000;

/// Words in a link or on a page that mean "this is how we hire".
const PHRASES: &[&str] = &[
    "hiring process",
    "interview process",
    "how we hire",
    "how we interview",
    "our interviews",
    "interviewing at",
    "recruitment process",
    "recruiting process",
    "application process",
    "what to expect",
];

/// A page about how the company hires.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub url: String,
    pub text: String,
}

fn mentions(text: &str) -> bool {
    let t = text.to_lowercase().replace(['-', '_', '/'], " ");
    PHRASES.iter().any(|p| t.contains(p))
}

/// The same site: the same host, or one inside the other (`careers.acme.com` and `acme.com`).
fn same_site(a: &Url, b: &Url) -> bool {
    let host = |u: &Url| {
        u.host_str()
            .unwrap_or("")
            .trim_start_matches("www.")
            .to_ascii_lowercase()
    };
    let (a, b) = (host(a), host(b));
    !a.is_empty()
        && (a == b || a.ends_with(&format!(".{b}")) || b.ends_with(&format!(".{a}")))
        && a.contains('.')
        && b.contains('.')
}

/// Links on the page whose address or words speak of the hiring process, in page order.
fn process_links(html: &str, base: &Url) -> Vec<Url> {
    let mut out: Vec<Url> = Vec::new();
    // Every piece after the first starts inside an <a> tag.
    for piece in html.split("<a ").skip(1) {
        let Some((tag, rest)) = piece.split_once('>') else {
            continue;
        };
        let Some(href) = attribute(tag, "href") else {
            continue;
        };
        let words = rest.split("</a").next().unwrap_or("");
        if !mentions(&format!("{href} {}", text_of_html(words))) {
            continue;
        }
        let Ok(full) = base.join(href.trim()) else {
            continue;
        };
        let Ok(full) = validate_url(full.as_str()) else {
            continue;
        };
        if same_site(&full, base) && full != *base && !out.contains(&full) {
            out.push(full);
        }
    }
    out
}

fn attribute<'a>(tag: &'a str, name: &str) -> Option<&'a str> {
    let after = tag.split_once(&format!("{name}="))?.1;
    match after.chars().next()? {
        q @ ('"' | '\'') => after[1..].split(q).next(),
        _ => after.split_whitespace().next(),
    }
}

/// The part of a page around where it speaks of the hiring process, or `None` when it does not.
fn about_process(html: &str) -> Option<String> {
    let text = text_of_html(html);
    let lines: Vec<&str> = text.lines().collect();
    let at = lines.iter().position(|l| mentions(l))?;
    let part = lines[at..].join("\n");
    // A lone menu entry says nothing.
    (part.split_whitespace().count() >= 40).then(|| part.chars().take(MAX_CHARS).collect())
}

async fn open(fetcher: &dyn Fetcher, url: &Url) -> Option<(Url, String)> {
    let (end, html) = fetcher.get_page(url.to_string()).await.ok()?;
    Some((validate_url(&end).ok()?, html))
}

/// Look for the page, starting at each address in turn. Nothing found is not an error.
pub async fn find(fetcher: &dyn Fetcher, starts: &[String]) -> Option<Page> {
    let starts = starts.iter().filter_map(|s| validate_url(s).ok());
    for start in starts.take(2) {
        let Some((end, html)) = open(fetcher, &start).await else {
            continue;
        };
        if let Some(link) = process_links(&html, &end).first() {
            if let Some((url, page)) = open(fetcher, link).await {
                if let Some(text) = about_process(&page) {
                    return Some(Page {
                        url: url.into(),
                        text,
                    });
                }
            }
        }
        if let Some(text) = about_process(&html) {
            return Some(Page {
                url: end.into(),
                text,
            });
        }
    }
    None
}

#[cfg(test)]
mod tests;
