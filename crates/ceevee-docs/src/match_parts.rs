//! A four-part local read of how a posting matches the person: keywords, title, qualifications and
//! responsibilities. Each part is 0 to 100, or `None` ("not enough data") when the posting or the
//! profile gives nothing to compare. A part with no data is never shown as 100 or 0, and the
//! overall figure needs at least two parts with data.

use crate::gap;
use serde::Serialize;

/// What we know about the person.
#[derive(Debug, Clone, Default)]
pub struct Person {
    pub skills: Vec<String>,
    /// Everything in the profile as text (summary, bullets).
    pub profile_text: String,
    /// Job titles the person holds, held, or is looking for.
    pub titles: Vec<String>,
    /// Years of experience, when the profile has dated jobs.
    pub years: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Part {
    /// `keywords`, `title`, `qualifications` or `responsibilities`.
    pub name: String,
    /// 0 to 100, or `None` when there is not enough data.
    pub score: Option<u8>,
    /// One plain sentence that says why.
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Breakdown {
    pub parts: Vec<Part>,
    /// The average of the parts that have data; `None` unless at least two do.
    pub overall: Option<u8>,
}

fn part(name: &str, score: Option<u8>, note: impl Into<String>) -> Part {
    Part {
        name: name.into(),
        score,
        note: note.into(),
    }
}

fn pct(num: usize, den: usize) -> u8 {
    ((num * 100 + den / 2) / den.max(1)).min(100) as u8
}

const STOP: &[&str] = &[
    "the", "and", "for", "with", "you", "our", "are", "will", "your", "that", "this", "from",
    "have", "has", "all", "who", "can", "a", "an", "of", "to", "in", "on", "as", "or", "be", "by",
    "at", "is", "it", "we", "their", "other", "such", "work", "team", "teams", "across",
];

fn content_words(s: &str) -> Vec<String> {
    let mut v: Vec<String> = s
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| w.len() > 2 && !STOP.contains(w))
        .map(str::to_owned)
        .collect();
    v.sort();
    v.dedup();
    v
}

fn keywords(body: &str, p: &Person) -> Part {
    let terms = gap::analyze(body, "", &p.profile_text, &p.skills);
    if terms.len() < 3 {
        return part(
            "keywords",
            None,
            "Not enough data: the posting names fewer than three skills or tools.",
        );
    }
    let have = terms
        .iter()
        .filter(|t| t.status == gap::Status::InProfile)
        .count();
    part(
        "keywords",
        Some(pct(have, terms.len())),
        format!(
            "Your profile shows {have} of the {} skills and tools the posting names.",
            terms.len()
        ),
    )
}

fn title(posting_title: &str, p: &Person) -> Part {
    let titles: Vec<&String> = p.titles.iter().filter(|t| !t.trim().is_empty()).collect();
    let want = content_words(posting_title);
    if titles.is_empty() || want.is_empty() {
        return part(
            "title",
            None,
            "Not enough data: add the job titles you hold or want to compare.",
        );
    }
    let (best, name) = titles
        .iter()
        .map(|t| {
            let have = content_words(t);
            let shared = want.iter().filter(|w| have.contains(w)).count();
            (pct(shared, want.len().max(have.len())), t.as_str())
        })
        .max_by_key(|(s, _)| *s)
        .unwrap_or((0, ""));
    let note = if best == 0 {
        "No title of yours shares a word with this one.".to_owned()
    } else {
        format!("Closest to your \"{name}\".")
    };
    part("title", Some(best), note)
}

/// The largest "N+ years" the posting asks for.
fn years_asked(body: &str) -> Option<u32> {
    let lower = body.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !(c.is_alphanumeric() || c == '+'))
        .filter(|w| !w.is_empty())
        .collect();
    let mut best = None;
    for (i, w) in words.iter().enumerate() {
        if matches!(*w, "years" | "yrs" | "year") && i > 0 {
            if let Ok(n) = words[i - 1].trim_end_matches('+').parse::<u32>() {
                if (1..=40).contains(&n) {
                    best = Some(best.map_or(n, |b: u32| b.max(n)));
                }
            }
        }
    }
    best
}

fn qualifications(body: &str, p: &Person) -> Part {
    let Some(asked) = years_asked(body) else {
        return part(
            "qualifications",
            None,
            "Not enough data: the posting does not say how many years it wants.",
        );
    };
    let Some(have) = p.years else {
        return part(
            "qualifications",
            None,
            format!("Not enough data: the posting wants {asked}+ years and your profile has no dated jobs."),
        );
    };
    let score = if have >= f64::from(asked) {
        100
    } else {
        ((have / f64::from(asked)) * 100.0).round() as u8
    };
    part(
        "qualifications",
        Some(score),
        format!("The posting wants {asked}+ years; your jobs add up to about {have:.0}."),
    )
}

/// The lines under a "responsibilities" style heading, or every bullet-like line.
fn responsibility_lines(body: &str) -> Vec<String> {
    let mut under = false;
    let mut out = Vec::new();
    for line in body.lines() {
        let t = line.trim();
        let low = t.to_lowercase();
        let bullet = t.starts_with(['-', '*', '•']) && t.len() > 12;
        if low.starts_with("responsibilities")
            || low.starts_with("what you'll do")
            || low.starts_with("what you will do")
            || low.starts_with("you will")
        {
            under = true;
            continue;
        }
        if low.starts_with("requirements")
            || low.starts_with("qualifications")
            || low.starts_with("what we're looking")
            || low.starts_with("benefits")
        {
            under = false;
        }
        if bullet {
            let text = t.trim_start_matches(['-', '*', '•', ' ']).to_owned();
            if under {
                out.push(text);
            }
        }
    }
    if out.len() >= 3 {
        out
    } else {
        Vec::new()
    }
}

fn responsibilities(body: &str, p: &Person) -> Part {
    let lines = responsibility_lines(body);
    if lines.len() < 3 || p.profile_text.trim().is_empty() {
        return part(
            "responsibilities",
            None,
            "Not enough data: the posting lists no duties, or your profile has no experience text.",
        );
    }
    let mine = content_words(&p.profile_text);
    let covered = lines
        .iter()
        .filter(|l| {
            let w = content_words(l);
            !w.is_empty() && w.iter().filter(|x| mine.contains(x)).count() * 100 >= w.len() * 30
        })
        .count();
    part(
        "responsibilities",
        Some(pct(covered, lines.len())),
        format!(
            "{covered} of the {} listed duties echo work in your profile.",
            lines.len()
        ),
    )
}

/// The four parts for one posting.
pub fn breakdown(posting_title: &str, posting_body: &str, p: &Person) -> Breakdown {
    let parts = vec![
        keywords(posting_body, p),
        title(posting_title, p),
        qualifications(posting_body, p),
        responsibilities(posting_body, p),
    ];
    let have: Vec<u32> = parts
        .iter()
        .filter_map(|x| x.score.map(u32::from))
        .collect();
    let overall = (have.len() >= 2)
        .then(|| (have.iter().sum::<u32>() as f64 / have.len() as f64).round() as u8);
    Breakdown { parts, overall }
}

/// About how many years the dated jobs span, from `YYYY` or `YYYY-MM` dates. An open end means
/// now. `None` when no job has a readable start.
pub fn years_from_dates(jobs: &[(Option<String>, Option<String>)], now: (i32, u32)) -> Option<f64> {
    fn ym(s: &str) -> Option<f64> {
        let mut it = s.trim().split(['-', '/']);
        let y: f64 = it.next()?.parse().ok()?;
        let m: f64 = it.next().and_then(|m| m.parse().ok()).unwrap_or(1.0);
        (1900.0..2200.0)
            .contains(&y)
            .then(|| y + (m.clamp(1.0, 12.0) - 1.0) / 12.0)
    }
    let now = f64::from(now.0) + (f64::from(now.1) - 1.0) / 12.0;
    let mut total = 0.0;
    let mut any = false;
    for (s, e) in jobs {
        let Some(start) = s.as_deref().and_then(ym) else {
            continue;
        };
        let end = e.as_deref().and_then(ym).unwrap_or(now);
        total += (end - start).max(0.0);
        any = true;
    }
    any.then_some(total)
}

#[cfg(test)]
mod tests;
