//! Find a company's job board from its name or from a careers link it was given.
//!
//! A pasted link is read directly. For a bare name, the company's website is read and its careers
//! page followed to the real board (Workday included); if that finds nothing the name is tried as
//! a board name on each supported board system. Every watched company without a board is looked up
//! again on later searches, wherever it came from (email, chat, the app, an outside AI app).

use crate::sources::{self, Board, BoardKind, Fetcher};
use crate::words;

/// The first part of a web address path, skipping a language such as `en-US`.
fn first_segment<'a>(mut parts: impl Iterator<Item = &'a str>) -> Option<&'a str> {
    let is_lang = |s: &str| s.len() == 5 && s.as_bytes()[2] == b'-';
    let first = parts.find(|p| !p.is_empty())?;
    if is_lang(first) {
        return parts.find(|p| !p.is_empty());
    }
    Some(first)
}

fn safe_token(t: &str) -> bool {
    !t.is_empty()
        && t.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// The board a careers link points at, such as `https://boards.greenhouse.io/stripe/jobs/1`.
pub fn board_from_url(url: &str) -> Option<(BoardKind, String)> {
    let u = url.trim();
    let u = u
        .strip_prefix("https://")
        .or_else(|| u.strip_prefix("http://"))
        .unwrap_or(u);
    let query = u.split('#').next()?.split_once('?').map_or("", |(_, q)| q);
    let path = u.split(['?', '#']).next()?;
    let mut parts = path.split('/');
    let host = parts.next()?.to_lowercase();
    let host = host.strip_prefix("www.").unwrap_or(&host).to_string();
    if let Some(prefix) = host.strip_suffix(".myworkdayjobs.com") {
        // tenant.wdN, then an optional language such as en-US, then the site name.
        let (tenant, wd) = prefix.split_once('.')?;
        let n = wd.strip_prefix("wd")?;
        let site = first_segment(parts)?;
        let token = format!("{tenant}:{n}:{site}");
        let ok = sources::workday_parts(&token).is_some();
        return ok.then_some((BoardKind::Workday, token));
    }
    // Workday's other address: wdN.myworkdaysite.com/recruiting/tenant/site.
    if let Some(n) = host
        .strip_suffix(".myworkdaysite.com")
        .and_then(|h| h.strip_prefix("wd"))
    {
        if first_segment(&mut parts)? != "recruiting" {
            return None;
        }
        let token = format!("{}:{n}:{}", parts.next()?, parts.next()?);
        let ok = sources::workday_parts(&token).is_some();
        return ok.then_some((BoardKind::Workday, token));
    }
    // Oracle Recruiting Cloud: host/hcmUI/CandidateExperience/<lang>/sites/<site>/...
    if host.ends_with(".oraclecloud.com") && path.contains("/CandidateExperience/") {
        let site = path
            .split("/sites/")
            .nth(1)?
            .split('/')
            .next()
            .filter(|s| !s.is_empty())?;
        let token = format!("{host}:{site}");
        let ok = sources::oracle_parts(&token).is_some();
        return ok.then_some((BoardKind::Oracle, token));
    }
    // Boards that give each company its own subdomain: name.recruitee.com.
    let own_path = host == "apply.workable.com";
    for (suffix, kind) in [
        (".recruitee.com", BoardKind::Recruitee),
        (".bamboohr.com", BoardKind::Bamboohr),
        (".breezy.hr", BoardKind::Breezy),
        (".pinpointhq.com", BoardKind::Pinpoint),
        (".teamtailor.com", BoardKind::Teamtailor),
        (".jobs.personio.de", BoardKind::Personio),
        (".jobs.personio.com", BoardKind::Personio),
        (".workable.com", BoardKind::Workable),
    ] {
        if let Some(name) = host.strip_suffix(suffix).filter(|_| !own_path) {
            let shared = [
                "www",
                "api",
                "app",
                "careers",
                "support",
                "help",
                "jobs",
                "career",
                "resources",
            ];
            return (safe_token(name) && !shared.contains(&name)).then(|| (kind, name.to_string()));
        }
    }
    // Boards that keep the company name first in the path: boards.greenhouse.io/stripe.
    let kind = match host.as_str() {
        "boards.greenhouse.io"
        | "job-boards.greenhouse.io"
        | "boards.eu.greenhouse.io"
        | "job-boards.eu.greenhouse.io" => BoardKind::Greenhouse,
        "jobs.lever.co" | "jobs.eu.lever.co" => BoardKind::Lever,
        "jobs.ashbyhq.com" => BoardKind::Ashby,
        "jobs.gem.com" => BoardKind::Gem,
        "jobs.smartrecruiters.com" | "careers.smartrecruiters.com" => BoardKind::SmartRecruiters,
        "apply.workable.com" => BoardKind::Workable,
        "ats.rippling.com" | "ats.us1.rippling.com" | "ats.eu1.rippling.com" => BoardKind::Rippling,
        _ => return None,
    };
    let mut first = first_segment(&mut parts)?;
    match (kind, first) {
        (BoardKind::Workable, "api") => return None,
        // A board shown inside a company's own site names the company in the query.
        (BoardKind::Greenhouse, "embed") => {
            first = query.split('&').find_map(|kv| kv.strip_prefix("for="))?;
        }
        // The application form: /oneclick-ui/company/<name>/publication/<id>.
        (BoardKind::SmartRecruiters, "oneclick-ui") => first = parts.nth(1)?,
        _ => {}
    }
    // Lever keeps European companies on servers of their own.
    let region = if host == "jobs.eu.lever.co" {
        sources::LEVER_EU
    } else {
        ""
    };
    safe_token(first).then(|| (kind, format!("{region}{first}")))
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
        if sources::confirm_board(fetcher, &board).await {
            return Some(board);
        }
    }
    // A careers page of the company's own: follow it to the board it uses.
    if looks_like_link(input) && board_from_url(input).is_none() {
        let url = if input.trim().starts_with("http") {
            input.trim().to_string()
        } else {
            format!("https://{}", input.trim())
        };
        return crate::discover::find_board(fetcher, &url, name, None).await;
    }
    None
}

/// Domains that say nothing about who a company is: free mail and the mail of board systems.
const NOT_A_SITE: &[&str] = &[
    "gmail.com",
    "googlemail.com",
    "yahoo.com",
    "outlook.com",
    "hotmail.com",
    "icloud.com",
    "aol.com",
    "linkedin.com",
    "indeed.com",
    "glassdoor.com",
    "ziprecruiter.com",
    "greenhouse.io",
    "greenhouse-mail.io",
    "lever.co",
    "ashbyhq.com",
    "myworkday.com",
    "myworkdayjobs.com",
    "smartrecruiters.com",
    "workable.com",
    "icims.com",
    "jobvite.com",
    "myworkdaysite.com",
    "recruitee.com",
    "bamboohr.com",
    "breezy.hr",
    "pinpointhq.com",
    "rippling.com",
    "teamtailor.com",
    "teamtailor-mail.com",
    "personio.de",
    "personio.com",
    "taleo.net",
    "successfactors.com",
    "successfactors.eu",
    "sapsf.com",
    "sapsf.eu",
    "ultipro.com",
    "ukg.com",
    "ukg.net",
    "applytojob.com",
    "paylocity.com",
    "adp.com",
    "oraclecloud.com",
    "dice.com",
];

/// The website at a domain, unless it belongs to a mail service, a job board or a hiring system.
pub(crate) fn site_of(domain: &str) -> Option<String> {
    let d = domain
        .trim()
        .trim_start_matches("http://")
        .trim_start_matches("https://");
    let d = d
        .trim_start_matches("www.")
        .split('/')
        .next()?
        .to_lowercase();
    let bare = !d.is_empty()
        && d.contains('.')
        && d.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '.');
    (bare
        && !NOT_A_SITE
            .iter()
            .any(|n| d == *n || d.ends_with(&format!(".{n}"))))
    .then(|| format!("https://{d}"))
}

/// Find the board for a company already in the database, by every route there is: its stored
/// careers page and website, the domains it has emailed from, a guessed website, and last of all
/// its name as a board name.
pub async fn find_for_company(
    db: &ceevee_db::Db,
    fetcher: &dyn Fetcher,
    company: &crate::companies::Company,
) -> Option<Board> {
    use sqlx::Row;
    // The built-in directory first: its entries are checked against the live board.
    for b in crate::directory::lookup(&company.name, &company.aliases) {
        if sources::confirm_board(fetcher, &b).await {
            return Some(b);
        }
    }
    let row = sqlx::query("SELECT website, careers_url, email_domains FROM company WHERE id = ?")
        .bind(company.id)
        .fetch_optional(db.pool())
        .await
        .ok()
        .flatten();
    let mut sites: Vec<String> = Vec::new();
    if let Some(r) = &row {
        let careers: Option<String> = r.get("careers_url");
        if let Some(c) = careers.filter(|c| looks_like_link(c)) {
            if let Some(b) = resolve(fetcher, &company.name, &c).await {
                return Some(b);
            }
            sites.push(c);
        }
        let site: Option<String> = r.get("website");
        sites.extend(site.as_deref().and_then(site_of));
        let doms: Vec<String> =
            serde_json::from_str(&r.get::<String, _>("email_domains")).unwrap_or_default();
        sites.extend(doms.iter().filter_map(|d| site_of(d)));
    }
    for s in sites {
        if let Some(b) = crate::discover::find_board(fetcher, &s, &company.name, None).await {
            return Some(b);
        }
    }
    // A guessed website must mention the company, so another company's site is not trusted.
    let norm = crate::companies::normalize_name(&company.name);
    let joined: String = norm.split(' ').collect();
    if joined.len() >= 3 && joined.chars().all(|c| c.is_ascii_alphanumeric()) {
        for host in [
            format!("https://www.{joined}.com"),
            format!("https://{joined}.com"),
        ] {
            if let Some(b) =
                crate::discover::find_board(fetcher, &host, &company.name, Some(&norm)).await
            {
                return Some(b);
            }
        }
    }
    resolve(fetcher, &company.name, &company.name).await
}

const CHECKED_KEY: &str = "search.board_checks";
/// A company whose board was not found is looked up again after this long.
const RETRY_HOURS: i64 = 6;
/// Companies looked up in one go, so a long list cannot stall a search.
const BATCH: usize = 24;
/// Lookups running at once.
const PARALLEL: usize = 4;

async fn load_checks(db: &ceevee_db::Db) -> std::collections::HashMap<i64, String> {
    sqlx::query_scalar::<_, String>("SELECT value FROM setting WHERE key = ?")
        .bind(CHECKED_KEY)
        .fetch_optional(db.pool())
        .await
        .ok()
        .flatten()
        .and_then(|v| serde_json::from_str(&v).ok())
        .unwrap_or_default()
}

fn due(checked: Option<&String>, now: &str) -> bool {
    let (Some(then), Ok(now)) = (checked, chrono::DateTime::parse_from_rfc3339(now)) else {
        return true;
    };
    match chrono::DateTime::parse_from_rfc3339(then) {
        Ok(t) => now.signed_duration_since(t).num_hours() >= RETRY_HOURS,
        Err(_) => true,
    }
}

/// Look up the board of every watched company that has none, skipping ones tried in the last few
/// hours. Returns the companies that now have a board.
pub async fn resolve_pending(
    db: &ceevee_db::Db,
    fetcher: &dyn Fetcher,
    now: &str,
    force: bool,
) -> ceevee_core::Result<Vec<crate::companies::Company>> {
    use futures_util::StreamExt;
    let mut checks = load_checks(db).await;
    let todo: Vec<_> = crate::companies::list(db)
        .await?
        .into_iter()
        .filter(|c| c.status == crate::companies::Status::Watchlist && c.board_token.is_none())
        .filter(|c| force || due(checks.get(&c.id), now))
        .take(BATCH)
        .collect();
    let results: Vec<_> = futures_util::stream::iter(todo)
        .map(|c| async move {
            let b = find_for_company(db, fetcher, &c).await;
            (c, b)
        })
        .buffer_unordered(PARALLEL)
        .collect()
        .await;
    let mut found = Vec::new();
    for (c, board) in results {
        checks.insert(c.id, now.to_string());
        if let Some(b) = board {
            crate::companies::set_board(db, c.id, Some((b.kind, &b.token))).await?;
            checks.remove(&c.id);
            found.push(crate::companies::get(db, c.id).await?);
        }
    }
    if let Ok(json) = serde_json::to_string(&checks) {
        sqlx::query(
            "INSERT INTO setting (key, value) VALUES (?, ?) \
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        )
        .bind(CHECKED_KEY)
        .bind(json)
        .execute(db.pool())
        .await
        .map_err(crate::db_err)?;
    }
    Ok(found)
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
        .trim_start_matches(sources::LEVER_EU)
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
    let board = match link.as_deref() {
        Some(l) => resolve(fetcher, &company.name, l).await,
        None => find_for_company(db, fetcher, &company).await,
    };
    // A careers link that no feed can read is kept, so the person can open it and let the browser
    // extension capture its jobs.
    if board.is_none() {
        if let Some(l) = link.as_deref().filter(|l| l.starts_with("http")) {
            crate::companies::set_careers_url(db, company.id, l).await?;
        }
    }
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
