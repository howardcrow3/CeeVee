//! Checking that a listed job is still there. Spreadsheets of jobs go stale: postings close, links
//! get mangled, and many sites answer "200 OK" with a search page instead of a 404.
//!
//! Where a link points at a known job board, the board's own list is the best proof: the job is
//! live when the board still lists it, and a dead link can be swapped for the board's current
//! posting of the same title. Anything else is opened and judged by what came back.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use futures_util::StreamExt;
use serde::{Deserialize, Serialize};

use super::Candidate;
use crate::postings::NewPosting;
use crate::resolve::board_from_url;
use crate::sources::{self, Board, BoardKind, Fetcher, Probe};
use crate::{companies, link, words};
use ceevee_db::Db;

/// What the check found out about one job.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum LinkState {
    /// The posting is still there.
    Live,
    /// The link now lives at another address.
    Moved { url: String },
    /// The link is dead, but the company's board has this job at a new address.
    Replaced { url: String, title: String },
    /// The posting is gone, closed, or the link only leads to a search page.
    Expired { reason: String },
    /// The check could not tell (the site refused, timed out, or needs a sign-in).
    Unchecked { reason: String },
    /// The row has no usable link.
    NoLink,
}

impl LinkState {
    /// The address to store for the job, when it is worth keeping.
    pub fn keep_url(&self, original: &str) -> Option<String> {
        match self {
            Self::Live | Self::Unchecked { .. } => Some(original.to_string()),
            Self::Moved { url } | Self::Replaced { url, .. } => Some(url.clone()),
            Self::Expired { .. } | Self::NoLink => None,
        }
    }
}

/// The check of one candidate, by its position in the list given.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checked {
    pub index: usize,
    pub state: LinkState,
}

const CLOSED_PHRASES: &[&str] = &[
    "no longer accepting applications",
    "no longer accepting",
    "no longer available",
    "this job is no longer",
    "this position is no longer",
    "position has been filled",
    "job has been filled",
    "posting has been closed",
    "posting is closed",
    "job has expired",
    "this job has expired",
    "job posting has expired",
    "this posting has expired",
    "job not found",
    "page not found",
    "the job you are looking for",
    "position is no longer open",
    "no longer open",
    "we couldn't find the job",
    "we could not find that job",
];

/// Last path words that mean a listing or search page, not one job.
const LISTING_ENDS: &[&str] = &[
    "jobs",
    "careers",
    "search",
    "openings",
    "positions",
    "open-positions",
    "job-search",
    "current-openings",
    "join-us",
];

fn segments(u: &url::Url) -> Vec<String> {
    u.path_segments()
        .map(|s| s.filter(|p| !p.is_empty()).map(str::to_lowercase).collect())
        .unwrap_or_default()
}

/// Judge a page that was opened: what the site answered, where the link ended up, what it says.
pub fn classify(original: &str, p: &Probe) -> LinkState {
    let unchecked = |why: &str| LinkState::Unchecked { reason: why.into() };
    match p.status {
        404 | 410 => {
            return LinkState::Expired {
                reason: format!("The page is gone ({}).", p.status),
            }
        }
        0 => return unchecked("The site did not answer."),
        401 | 403 | 429 => return unchecked("The site would not let CeeVee look."),
        s if s >= 500 => return unchecked("The site had a problem."),
        s if !(200..300).contains(&s) => return unchecked("The site gave an unexpected answer."),
        _ => {}
    }
    let (Ok(o), Ok(f)) = (url::Url::parse(original), url::Url::parse(&p.final_url)) else {
        return LinkState::Live;
    };
    let (os, fs) = (segments(&o), segments(&f));
    let fq = f.query().unwrap_or("").to_lowercase();
    let last = fs.last().map(String::as_str).unwrap_or("");
    if fs
        .iter()
        .any(|s| s.contains("login") || s.contains("signin") || s.contains("sso"))
        && !os.iter().any(|s| s.contains("login"))
    {
        return unchecked("The page asks for a sign-in.");
    }
    let moved = url_key(original) != url_key(&p.final_url);
    let to_search = fq.contains("error=true")
        || fq.contains("notfound")
        || fq.contains("not-found")
        || fq.contains("expired")
        || (moved
            && LISTING_ENDS.contains(&last)
            && !LISTING_ENDS.contains(&os.last().map(String::as_str).unwrap_or("")))
        || (moved && fs.len() < os.len() && fs.len() <= 1)
        || (moved && fs.iter().any(|s| s == "search") && !os.iter().any(|s| s == "search"));
    if to_search {
        return LinkState::Expired {
            reason: "The link now leads to a list of jobs, not this posting.".into(),
        };
    }
    let text: String = link::text_of_html(&p.body)
        .chars()
        .take(30_000)
        .collect::<String>()
        .to_lowercase();
    if let Some(phrase) = CLOSED_PHRASES.iter().find(|ph| text.contains(*ph)) {
        // A long page that mentions it in passing is not a closed posting.
        if text.len() < 6_000 || text[..text.len().min(1_500)].contains(phrase) {
            return LinkState::Expired {
                reason: "The page says the job is closed.".into(),
            };
        }
    }
    if moved {
        return LinkState::Moved {
            url: p.final_url.clone(),
        };
    }
    LinkState::Live
}

/// An address with the parts that vary removed, for comparing two links to one posting.
pub fn url_key(u: &str) -> String {
    let u = u.trim().to_lowercase();
    let u = u.split(['#', '?']).next().unwrap_or("");
    let u = u
        .trim_start_matches("https://")
        .trim_start_matches("http://")
        .trim_start_matches("www.");
    let u = u.trim_end_matches('/');
    u.strip_suffix("/apply").unwrap_or(u).to_string()
}

/// The board's own page about one job, for boards whose lists are too long to read whole.
pub fn detail_url(kind: BoardKind, token: &str, link: &str) -> Option<String> {
    match kind {
        BoardKind::Workday => {
            let (tenant, n, site) = sources::workday_parts(token)?;
            let u = url::Url::parse(link).ok()?;
            let path = u.path();
            let rest = &path[path.find("/job/")?..];
            let rest = rest.trim_end_matches('/').trim_end_matches("/apply");
            Some(format!(
                "https://{tenant}.wd{n}.myworkdayjobs.com/wday/cxs/{tenant}/{site}{rest}"
            ))
        }
        BoardKind::SmartRecruiters => {
            let id = job_id(link)?;
            Some(format!(
                "https://api.smartrecruiters.com/v1/companies/{token}/postings/{id}"
            ))
        }
        _ => None,
    }
}

/// The part of a job link that names the job: a UUID, a long number, or a Workday request id.
pub fn job_id(u: &str) -> Option<String> {
    let lower = u.to_lowercase();
    let mut best: Option<String> = None;
    // A UUID anywhere.
    let b = lower.as_bytes();
    for i in 0..lower.len().saturating_sub(35) {
        let s = &lower[i..i + 36];
        if s.as_bytes()[8] == b'-'
            && s.as_bytes()[13] == b'-'
            && s.as_bytes()[18] == b'-'
            && s.as_bytes()[23] == b'-'
            && s.chars().all(|c| c.is_ascii_hexdigit() || c == '-')
        {
            return Some(s.to_string());
        }
    }
    let _ = b;
    // Workday: `..._R12525` or `..._JR-0111071` at the end of the path.
    let path = lower.split(['?', '#']).next().unwrap_or("");
    let path = path.trim_end_matches("/apply").trim_end_matches('/');
    if lower.contains("myworkday") {
        if let Some((_, id)) = path.rsplit_once('_') {
            if id.chars().any(|c| c.is_ascii_digit()) {
                return Some(id.to_string());
            }
        }
    }
    // The longest run of digits.
    let mut run = String::new();
    for c in lower.chars().chain(std::iter::once(' ')) {
        if c.is_ascii_digit() {
            run.push(c);
        } else {
            if run.len() >= 5 && best.as_ref().is_none_or(|b| run.len() > b.len()) {
                best = Some(run.clone());
            }
            run.clear();
        }
    }
    best
}

fn contains_token(hay: &str, tok: &str) -> bool {
    let hay = hay.to_lowercase();
    let mut from = 0;
    while let Some(i) = hay[from..].find(tok) {
        let s = from + i;
        let e = s + tok.len();
        let before = hay[..s]
            .chars()
            .next_back()
            .is_none_or(|c| !c.is_alphanumeric());
        let after = hay[e..].chars().next().is_none_or(|c| !c.is_alphanumeric());
        if before && after {
            return true;
        }
        from = s + 1;
    }
    false
}

/// Whether a board's posting is the job the link names.
pub fn same_posting(link: &str, feed_url: &str) -> bool {
    url_key(link) == url_key(feed_url)
        || job_id(link).is_some_and(|id| contains_token(feed_url, &id))
}

fn similarity(a: &str, b: &str) -> f64 {
    let (a, b) = (words(a), words(b));
    let a: HashSet<&str> = a.split(' ').filter(|w| !w.is_empty()).collect();
    let b: HashSet<&str> = b.split(' ').filter(|w| !w.is_empty()).collect();
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    a.intersection(&b).count() as f64 / a.union(&b).count() as f64
}

const LEVEL_WORDS: &[&str] = &[
    "sr",
    "senior",
    "jr",
    "junior",
    "associate",
    "assoc",
    "principal",
    "staff",
    "lead",
    "head",
    "vp",
    "vice",
    "president",
    "chief",
    "director",
    "manager",
    "intern",
    "ii",
    "iii",
    "iv",
    "group",
    "executive",
    "svp",
    "evp",
];

/// The level words of a title, so "Director" is not taken for "Senior Director".
fn levels(title: &str) -> std::collections::BTreeSet<String> {
    let mut set: std::collections::BTreeSet<String> = words(title)
        .split(' ')
        .filter(|w| LEVEL_WORDS.contains(w))
        .map(|w| match w {
            "sr" => "senior",
            "jr" => "junior",
            "assoc" => "associate",
            w => w,
        })
        .map(str::to_string)
        .collect();
    if set.contains("vice") {
        set.insert("vp".into());
    }
    set
}

/// The board's posting that is the same job under a new address: the same title, and where both
/// give a place, a place that overlaps.
pub fn find_replacement<'a>(c: &Candidate, feed: &'a [NewPosting]) -> Option<&'a NewPosting> {
    feed.iter()
        .filter(|p| similarity(&p.title, &c.title) >= 0.8 && levels(&p.title) == levels(&c.title))
        .filter(|p| match (&p.location, &c.location) {
            (Some(a), Some(b)) => {
                similarity(a, b) > 0.0 || words(a).contains("remote") && words(b).contains("remote")
            }
            _ => true,
        })
        .max_by(|a, b| {
            similarity(&a.title, &c.title)
                .partial_cmp(&similarity(&b.title, &c.title))
                .unwrap_or(std::cmp::Ordering::Equal)
        })
}

type Feeds = HashMap<(String, String), Option<Vec<NewPosting>>>;

async fn load_feeds(fetcher: &dyn Fetcher, boards: Vec<Board>, cancel: &AtomicBool) -> Feeds {
    futures_util::stream::iter(boards)
        .map(|b| async move {
            if cancel.load(Ordering::Relaxed) {
                return ((b.kind.as_str().to_string(), b.token), None);
            }
            let feed = sources::fetch_board(fetcher, &b)
                .await
                .ok()
                .filter(|f| !f.is_empty());
            ((b.kind.as_str().to_string(), b.token), feed)
        })
        .buffer_unordered(4)
        .collect::<Vec<_>>()
        .await
        .into_iter()
        .collect()
}

/// The board a company is known to use: the one in its link, a watched company's, or the bundled
/// directory's (confirmed live).
async fn company_board(db: &Db, fetcher: &dyn Fetcher, c: &Candidate) -> Option<Board> {
    if let Some((kind, token)) = c.url.as_deref().and_then(board_from_url) {
        return Some(Board {
            kind,
            token,
            company: c.company.clone(),
        });
    }
    let want = companies::normalize_name(&c.company);
    let known = companies::list(db).await.ok()?.into_iter().find(|k| {
        companies::normalize_name(&k.name) == want
            || k.aliases
                .iter()
                .any(|a| companies::normalize_name(a) == want)
    });
    if let Some(k) = &known {
        if let (Some(ats), Some(token)) = (
            k.ats.as_deref().and_then(BoardKind::parse),
            k.board_token.clone(),
        ) {
            return Some(Board {
                kind: ats,
                token,
                company: k.name.clone(),
            });
        }
    }
    let aliases = known.map(|k| k.aliases).unwrap_or_default();
    for b in crate::directory::lookup(&c.company, &aliases) {
        if sources::confirm_board(fetcher, &b).await {
            return Some(b);
        }
    }
    None
}

/// Check every candidate. `progress(done, total)` is called as results come in; setting `cancel`
/// stops early, leaving the rest unchecked.
pub async fn check_all(
    db: &Db,
    fetcher: &dyn Fetcher,
    cands: &[Candidate],
    progress: &(dyn Fn(usize, usize) + Send + Sync),
    cancel: &AtomicBool,
) -> Vec<Checked> {
    let total = cands.len();
    let done = AtomicUsize::new(0);
    let tick = || progress(done.fetch_add(1, Ordering::Relaxed) + 1, total);
    let mut state: Vec<Option<LinkState>> = vec![None; total];

    // 1. Rows with no link, or one that is not a public web address.
    for (i, c) in cands.iter().enumerate() {
        match c.url.as_deref() {
            None => state[i] = Some(LinkState::NoLink),
            Some(u) if link::validate_url(u).is_err() => {
                state[i] = Some(LinkState::Unchecked {
                    reason: "That is not a web link.".into(),
                });
            }
            _ => {}
        }
        if state[i].is_some() {
            tick();
        }
    }

    // 2. Links to a known board: ask the board.
    let mut by_board: BTreeMap<(String, String), Vec<usize>> = BTreeMap::new();
    let mut boards: Vec<Board> = Vec::new();
    for (i, c) in cands.iter().enumerate() {
        if state[i].is_some() {
            continue;
        }
        if let Some((kind, token)) = c.url.as_deref().and_then(board_from_url) {
            let key = (kind.as_str().to_string(), token.clone());
            if !by_board.contains_key(&key) {
                boards.push(Board {
                    kind,
                    token,
                    company: c.company.clone(),
                });
            }
            by_board.entry(key).or_default().push(i);
        }
    }
    let mut feeds = load_feeds(fetcher, boards, cancel).await;
    let mut detail: Vec<(usize, Option<LinkState>)> = Vec::new();
    for ((kind, token), idxs) in &by_board {
        let Some(kind) = BoardKind::parse(kind) else {
            continue;
        };
        let feed = feeds
            .get(&(kind.as_str().to_string(), token.clone()))
            .and_then(|f| f.as_deref());
        // A board whose list is cut short (Workday, SmartRecruiters) cannot prove a job gone.
        let full_list = !matches!(kind, BoardKind::Workday | BoardKind::SmartRecruiters);
        if feed.is_none() && full_list {
            continue;
        }
        for &i in idxs {
            let c = &cands[i];
            let url = c.url.as_deref().unwrap_or("");
            let replacement =
                feed.and_then(|f| find_replacement(c, f))
                    .map(|r| LinkState::Replaced {
                        url: r.url.clone(),
                        title: r.title.clone(),
                    });
            if feed.is_some_and(|f| f.iter().any(|p| same_posting(url, &p.url))) {
                state[i] = Some(LinkState::Live);
                tick();
            } else if full_list {
                state[i] = Some(replacement.unwrap_or(LinkState::Expired {
                    reason: "The company's job board no longer lists it.".into(),
                }));
                tick();
            } else {
                detail.push((i, replacement));
            }
        }
    }

    // 2b. Boards with long lists: ask the board about the one job.
    for (i, replacement) in detail {
        let c = &cands[i];
        let url = c.url.as_deref().unwrap_or("");
        let s = match c
            .url
            .as_deref()
            .and_then(board_from_url)
            .and_then(|(k, t)| detail_url(k, &t, url))
        {
            Some(d) if !cancel.load(Ordering::Relaxed) => {
                let p = fetcher.probe(d).await;
                match p.status {
                    200..=299 => LinkState::Live,
                    404 | 410 => replacement.unwrap_or(LinkState::Expired {
                        reason: "The company's job board no longer has it.".into(),
                    }),
                    _ => replacement.unwrap_or(LinkState::Unchecked {
                        reason: "The company's job board did not answer.".into(),
                    }),
                }
            }
            _ => LinkState::Unchecked {
                reason: "The check was stopped or could not be made.".into(),
            },
        };
        state[i] = Some(s);
        tick();
    }

    // 3. Everything else: open the page.
    let pending: Vec<usize> = (0..total).filter(|i| state[*i].is_none()).collect();
    let probed: Vec<(usize, LinkState)> = futures_util::stream::iter(pending)
        .map(|i| async move {
            if cancel.load(Ordering::Relaxed) {
                return (
                    i,
                    LinkState::Unchecked {
                        reason: "Stopped before this one.".into(),
                    },
                );
            }
            let url = cands[i].url.clone().unwrap_or_default();
            let p = fetcher.probe(url.clone()).await;
            (i, classify(&url, &p))
        })
        .buffer_unordered(6)
        .inspect(|_| tick())
        .collect()
        .await;
    for (i, s) in probed {
        state[i] = Some(s);
    }

    // 4. Dead links with no board in the link: look for the same job on the company's board.
    for i in 0..total {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        if !matches!(state[i], Some(LinkState::Expired { .. }))
            || by_board.values().any(|v| v.contains(&i))
        {
            continue;
        }
        let Some(board) = company_board(db, fetcher, &cands[i]).await else {
            continue;
        };
        let key = (board.kind.as_str().to_string(), board.token.clone());
        if !feeds.contains_key(&key) {
            let more = load_feeds(fetcher, vec![board], cancel).await;
            feeds.extend(more);
        }
        if let Some(Some(feed)) = feeds.get(&key) {
            if let Some(r) = find_replacement(&cands[i], feed) {
                state[i] = Some(LinkState::Replaced {
                    url: r.url.clone(),
                    title: r.title.clone(),
                });
            }
        }
    }

    state
        .into_iter()
        .enumerate()
        .map(|(index, s)| Checked {
            index,
            state: s.unwrap_or(LinkState::NoLink),
        })
        .collect()
}
