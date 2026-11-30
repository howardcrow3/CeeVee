//! Find a company's job board from its name or from a careers link it was given.
//!
//! A pasted link is read directly. A bare name is tried as a board name on each supported board
//! system, and the first one that answers with a real job list wins. Workday names cannot be
//! guessed, so a Workday board needs its careers link.

use crate::sources::{self, Board, BoardKind, Fetcher};
use crate::words;

/// The board a careers link points at, such as `https://boards.greenhouse.io/stripe/jobs/1`.
pub fn board_from_url(url: &str) -> Option<(BoardKind, String)> {
    let u = url.trim();
    let u = u
        .strip_prefix("https://")
        .or_else(|| u.strip_prefix("http://"))
        .unwrap_or(u);
    let mut parts = u.split(['/', '?', '#']);
    let host = parts.next()?.to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    if let Some(prefix) = host.strip_suffix(".myworkdayjobs.com") {
        // tenant.wdN, then an optional language such as en-US, then the site name.
        let (tenant, wd) = prefix.split_once('.')?;
        let n = wd.strip_prefix("wd")?;
        let mut rest = parts.filter(|p| !p.is_empty());
        let mut site = rest.next()?;
        let is_lang = |s: &str| s.len() == 5 && s.as_bytes()[2] == b'-';
        if is_lang(site) {
            site = rest.next()?;
        }
        let token = format!("{tenant}:{n}:{site}");
        let ok = sources::workday_parts(&token).is_some();
        return ok.then_some((BoardKind::Workday, token));
    }
    let first = parts.next().filter(|p| !p.is_empty())?;
    let kind = match host.as_str() {
        "boards.greenhouse.io" | "job-boards.greenhouse.io" | "boards.eu.greenhouse.io" => {
            BoardKind::Greenhouse
        }
        "jobs.lever.co" => BoardKind::Lever,
        "jobs.ashbyhq.com" => BoardKind::Ashby,
        _ => return None,
    };
    let ok = first
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
    ok.then(|| (kind, first.to_string()))
}

/// Board names worth trying for a company name, most likely first.
pub fn slugs(name: &str) -> Vec<String> {
    let norm = crate::companies::normalize_name(name);
    let parts: Vec<&str> = norm.split(' ').filter(|p| !p.is_empty()).collect();
    let mut out: Vec<String> = Vec::new();
    let mut push = |s: String| {
        if !s.is_empty()
            && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && !out.contains(&s)
        {
            out.push(s);
        }
    };
    push(parts.join(""));
    push(parts.join("-"));
    if let Some(first) = parts.first() {
        push((*first).to_string());
    }
    out
}

fn looks_like_link(s: &str) -> bool {
    let t = s.trim();
    t.starts_with("http://") || t.starts_with("https://") || (t.contains('/') && t.contains('.'))
}

/// Find the board for a company. `input` is a name or a careers link; `name` is what to store the
/// company under. Returns `None` when nothing answers.
pub async fn resolve(fetcher: &dyn Fetcher, name: &str, input: &str) -> Option<Board> {
    let mut tries: Vec<(BoardKind, String)> = Vec::new();
    if looks_like_link(input) {
        tries.extend(board_from_url(input));
    } else {
        for slug in slugs(input) {
            for kind in [BoardKind::Greenhouse, BoardKind::Lever, BoardKind::Ashby] {
                tries.push((kind, slug.clone()));
            }
        }
    }
    for (kind, token) in tries {
        let board = Board {
            kind,
            token,
            company: name.to_string(),
        };
        if let Ok(body) = sources::fetch_page(fetcher, &board, 0).await {
            if sources::parse_feed(&board, &body).is_ok() {
                return Some(board);
            }
        }
    }
    None
}

/// Whether a link is a Workday careers page.
pub fn is_workday(url: &str) -> bool {
    words(url).contains("myworkdayjobs")
}

/// What adding a watched company did.
#[derive(Debug, Clone)]
pub struct Added {
    pub company: crate::companies::Company,
    /// The board that was found, if any.
    pub board: Option<Board>,
    /// A plain sentence about a board that could not be set up, such as Workday.
    pub note: Option<String>,
}

/// Name made from a board token, for when only a link was given: `scale-ai` becomes `Scale Ai`.
fn name_from_token(token: &str) -> String {
    token
        .split(['-', '_'])
        .filter(|w| !w.is_empty())
        .map(|w| {
            let mut c = w.chars();
            c.next()
                .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
                .unwrap_or_default()
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Watch a company. `name` may be a company name or a careers link; `link` is an optional careers
/// link for a name. The board is found automatically where possible.
pub async fn add_watched(
    db: &ceevee_db::Db,
    fetcher: &dyn Fetcher,
    name: &str,
    link: Option<&str>,
) -> ceevee_core::Result<Added> {
    let name = name.trim();
    let (name, link) = match (
        looks_like_link(name),
        link.map(str::trim).filter(|l| !l.is_empty()),
    ) {
        (true, None) => match board_from_url(name) {
            Some((_, t)) => (name_from_token(&t), Some(name.to_string())),
            None => (name.to_string(), Some(name.to_string())),
        },
        (_, l) => (name.to_string(), l.map(str::to_string)),
    };
    let company = crate::companies::watch(db, &name).await?;
    let mut note = None;
    let input = link.as_deref().unwrap_or(&company.name);
    let board = resolve(fetcher, &company.name, input).await;
    match &board {
        Some(b) => crate::companies::set_board(db, company.id, Some((b.kind, &b.token))).await?,
        None if link.as_deref().is_some_and(is_workday) => {
            note = Some(format!(
                "I could not read that Workday page. {} is on your list; check the link is its careers page and try again.",
                company.name
            ));
        }
        None => {
            note = Some(format!(
                "I could not find a job board for {}. Paste a link to its careers page and I will try again.",
                company.name
            ));
        }
    }
    let company = crate::companies::get(db, company.id).await?;
    Ok(Added {
        company,
        board,
        note,
    })
}

#[cfg(test)]
mod tests;
