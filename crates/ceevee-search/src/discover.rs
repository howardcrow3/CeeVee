//! Find a company's job board by reading its own website.
//!
//! Most big employers do not use their name as a board name. Their careers page links (or
//! redirects) to the real board, so this reads the home page, follows the careers links, and looks
//! for a link to a board system we can read, Workday included. A board is only accepted once its
//! feed answers with a real job list.

use crate::resolve::board_from_url;
use crate::sources::{self, Board, BoardKind, Fetcher};

/// Careers pages tried in turn when the home page does not link to one.
const COMMON_PATHS: &[&str] = &["/careers", "/jobs", "/about/careers", "/company/careers"];
/// Careers links followed from one page.
const MAX_FOLLOW: usize = 4;

/// Every web address in `text`, cut at the characters that end one.
fn urls_in(text: &str) -> Vec<String> {
    let text = text.replace("\\/", "/").replace("&amp;", "&");
    let mut out = Vec::new();
    let mut rest = text.as_str();
    while let Some(i) = rest.find("http") {
        let tail = &rest[i..];
        let looks = tail.starts_with("http://") || tail.starts_with("https://");
        let end = tail
            .find(|c: char| c.is_whitespace() || "\"'<>()\\`".contains(c))
            .unwrap_or(tail.len());
        if looks {
            out.push(tail[..end].to_string());
        }
        rest = &tail[end.max(4)..];
    }
    out
}

/// Board links found in a page: anything that points at a board system we can read.
pub fn board_links(html: &str) -> Vec<(BoardKind, String)> {
    let mut out: Vec<(BoardKind, String)> = Vec::new();
    for u in urls_in(html) {
        if let Some(b) = board_from_url(&u) {
            if !out.contains(&b) {
                out.push(b);
            }
        }
    }
    out
}

fn origin(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    Some(format!("{}://{}", u.scheme(), u.host_str()?))
}

/// Links on a page that look like they lead to jobs, as full addresses, best first.
pub fn careers_links(html: &str, base: &str) -> Vec<String> {
    let Ok(base) = url::Url::parse(base) else {
        return Vec::new();
    };
    let lower = html.to_lowercase();
    let mut scored: Vec<(u8, String)> = Vec::new();
    let mut rest = lower.as_str();
    let mut offset = 0;
    while let Some(i) = rest.find("href=") {
        let after = &rest[i + 5..];
        let q = after.chars().next();
        let (val, used) = match q {
            Some(c @ ('"' | '\'')) => match after[1..].find(c) {
                Some(e) => (&after[1..1 + e], i + 5 + e + 2),
                None => break,
            },
            _ => {
                let e = after
                    .find(|c: char| c.is_whitespace() || c == '>')
                    .unwrap_or(after.len());
                (&after[..e], i + 5 + e)
            }
        };
        // The text of the link, up to the closing tag, helps rank "Join us" style links.
        let text_start = offset + used;
        let text: String = lower[text_start.min(lower.len())..]
            .split("</a>")
            .next()
            .unwrap_or("")
            .chars()
            .take(120)
            .collect();
        let hay = format!("{val} {text}");
        let score = if val.contains("career") || val.contains("/jobs") || val.contains("join-us") {
            2
        } else if hay.contains("career")
            || hay.contains("we're hiring")
            || hay.contains("open roles")
            || hay.contains("job openings")
        {
            1
        } else {
            0
        };
        if score > 0 && !val.starts_with("mailto:") && !val.starts_with("javascript:") {
            if let Ok(full) = base.join(val.trim()) {
                if matches!(full.scheme(), "http" | "https") {
                    let mut full = full;
                    full.set_fragment(None);
                    scored.push((score, full.to_string()));
                }
            }
        }
        offset += used;
        rest = &rest[used.min(rest.len())..];
    }
    scored.sort_by_key(|s| std::cmp::Reverse(s.0));
    let mut out: Vec<String> = Vec::new();
    for (_, u) in scored {
        if !out.contains(&u) {
            out.push(u);
        }
    }
    out
}

/// Check that a board answers with a job list, and return it with the company's name.
async fn confirm(
    fetcher: &dyn Fetcher,
    kind: BoardKind,
    token: &str,
    company: &str,
) -> Option<Board> {
    let board = Board {
        kind,
        token: token.to_string(),
        company: company.to_string(),
    };
    let body = sources::fetch_page(fetcher, &board, 0).await.ok()?;
    sources::parse_feed(&board, &body).ok()?;
    Some(board)
}

/// Read one page and any board it points at. Returns the board, and the careers links to follow.
async fn read_page(
    fetcher: &dyn Fetcher,
    url: &str,
    company: &str,
) -> (Option<Board>, Vec<String>, Option<String>) {
    let Ok((end, html)) = fetcher.get_page(url.to_string()).await else {
        return (None, Vec::new(), None);
    };
    // A careers link that redirects to the board is the common case.
    let mut found: Vec<(BoardKind, String)> = board_from_url(&end).into_iter().collect();
    found.extend(board_links(&html));
    for (k, t) in found {
        if let Some(b) = confirm(fetcher, k, &t, company).await {
            return (Some(b), Vec::new(), Some(html));
        }
    }
    (None, careers_links(&html, &end), Some(html))
}

/// Find the board by reading the website at `site` (a web address). `expect`, when given, must
/// appear in the home page, so a guessed address that belongs to someone else is not trusted.
pub async fn find_board(
    fetcher: &dyn Fetcher,
    site: &str,
    company: &str,
    expect: Option<&str>,
) -> Option<Board> {
    let (board, mut follow, html) = read_page(fetcher, site, company).await;
    if let (Some(want), Some(html)) = (expect, html.as_deref()) {
        if !html.to_lowercase().contains(want) {
            return None;
        }
    } else if expect.is_some() {
        return None;
    }
    if board.is_some() {
        return board;
    }
    if let Some(o) = origin(site) {
        for p in COMMON_PATHS {
            let u = format!("{o}{p}");
            if !follow.contains(&u) {
                follow.push(u);
            }
        }
    }
    let mut tried: Vec<String> = vec![site.to_string()];
    for u in follow.into_iter().take(MAX_FOLLOW + COMMON_PATHS.len()) {
        if tried.contains(&u) {
            continue;
        }
        tried.push(u.clone());
        let (board, deeper, _) = read_page(fetcher, &u, company).await;
        if board.is_some() {
            return board;
        }
        // One more level: a careers hub often links to the board from its own page.
        for d in deeper.into_iter().take(2) {
            if tried.contains(&d) {
                continue;
            }
            tried.push(d.clone());
            if let (Some(b), _, _) = read_page(fetcher, &d, company).await {
                return Some(b);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests;
