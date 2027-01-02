//! Finding which column is which. Headers vary from site to site ("Job Title", "Position",
//! "Role"), so columns are matched by name first and by what the cells hold second. When that is
//! not enough, the caller can ask the local AI with [`ai_prompt`] and check its answer with
//! [`from_ai`].

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::table::Table;

/// Which column (counting from 0) holds each field. `header` is the row with the column names.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mapping {
    pub header: usize,
    pub company: Option<usize>,
    pub title: Option<usize>,
    pub location: Option<usize>,
    pub url: Option<usize>,
    pub description: Option<usize>,
    pub about_company: Option<usize>,
    pub pay: Option<usize>,
}

impl Mapping {
    /// A job needs at least a company and a title.
    pub fn complete(&self) -> bool {
        self.company.is_some() && self.title.is_some()
    }
}

/// Field names a header may have, best first. A header equal to one scores 3, one that contains
/// it 1.
const COMPANY: &[&str] = &[
    "company",
    "company name",
    "employer",
    "organization",
    "organisation",
    "account",
];
const TITLE: &[&str] = &[
    "job title",
    "title",
    "position",
    "role",
    "job",
    "position title",
    "opening",
];
const LOCATION: &[&str] = &["location", "job location", "city", "where", "office"];
const URL: &[&str] = &[
    "url",
    "job url",
    "link",
    "job link",
    "posting url",
    "apply",
    "apply link",
    "application url",
    "job posting",
];
const DESCRIPTION: &[&str] = &[
    "job description",
    "jobdescription",
    "description",
    "details",
    "summary",
    "responsibilities",
];
const ABOUT: &[&str] = &[
    "codescription",
    "company description",
    "company overview",
    "about company",
    "about the company",
    "company summary",
    "company blurb",
    "company info",
];
const PAY: &[&str] = &["salary", "pay", "compensation", "salary range", "pay range"];

fn norm(h: &str) -> String {
    h.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn score(header: &str, names: &[&str]) -> u8 {
    let h = norm(header);
    if h.is_empty() {
        return 0;
    }
    if names.iter().any(|n| h == *n) {
        return 3;
    }
    let spaced = format!(" {h} ");
    if names.iter().any(|n| spaced.contains(&format!(" {n} "))) {
        return 1;
    }
    0
}

fn looks_like_link(s: &str) -> bool {
    let s = s.trim();
    (s.starts_with("http://") || s.starts_with("https://")) && !s.contains(' ')
}

/// The row that holds the column names: the first of the top rows that names a company or a title.
fn header_row(t: &Table) -> usize {
    t.rows
        .iter()
        .take(10)
        .position(|r| {
            r.iter().any(|c| score(&c.text, COMPANY) >= 3)
                && r.iter().any(|c| score(&c.text, TITLE) >= 3)
        })
        .or_else(|| {
            t.rows.iter().take(10).position(|r| {
                r.iter()
                    .any(|c| score(&c.text, COMPANY) > 0 || score(&c.text, TITLE) > 0)
            })
        })
        .unwrap_or(0)
}

/// Guess the mapping from the headers and the cells under them.
pub fn guess(t: &Table) -> Mapping {
    let header = header_row(t);
    let Some(head) = t.rows.get(header) else {
        return Mapping::default();
    };
    let mut taken = vec![false; head.len()];
    let mut pick = |names: &[&str]| -> Option<usize> {
        let best = head
            .iter()
            .enumerate()
            .filter(|(i, _)| !taken[*i])
            .map(|(i, c)| (score(&c.text, names), i))
            .filter(|(s, _)| *s > 0)
            .max_by_key(|(s, i)| (*s, std::cmp::Reverse(*i)))?;
        taken[best.1] = true;
        Some(best.1)
    };
    // Specific fields first, so "Company Description" is not taken for the company.
    let about_company = pick(ABOUT);
    let url = pick(URL);
    let company = pick(COMPANY);
    let title = pick(TITLE);
    let location = pick(LOCATION);
    let pay = pick(PAY);
    let description = pick(DESCRIPTION);
    let mut m = Mapping {
        header,
        company,
        title,
        location,
        url,
        description,
        about_company,
        pay,
    };
    // No link column by name: a column of links, if there is one.
    if m.url.is_none() {
        let body = &t.rows[(header + 1).min(t.rows.len())..];
        m.url = (0..head.len()).find(|&c| {
            let n = body
                .iter()
                .filter(|r| r.get(c).is_some_and(|x| !x.text.is_empty()))
                .count();
            n > 0
                && body
                    .iter()
                    .filter(|r| r.get(c).is_some_and(|x| looks_like_link(&x.text)))
                    .count()
                    * 2
                    > n
        });
    }
    m
}

/// What to ask the local AI when the headers do not make the columns clear.
pub fn ai_prompt(t: &Table) -> String {
    let header = header_row(t);
    let mut s = String::from(
        "Here are the first rows of a spreadsheet of job listings. Say which column (counting \
         from 0) holds each field. Answer with only JSON like \
         {\"company\":0,\"title\":1,\"location\":2,\"url\":null,\"description\":4,\"about_company\":3,\"pay\":null}. \
         Use null for a field the sheet does not have.\n\n",
    );
    for (n, row) in t.rows.iter().skip(header).take(4).enumerate() {
        let cells: Vec<String> = row
            .iter()
            .enumerate()
            .map(|(i, c)| format!("{i}: {}", c.text.chars().take(60).collect::<String>()))
            .collect();
        s.push_str(&format!("row {n}: {}\n", cells.join(" | ")));
    }
    s
}

/// Read the AI's JSON answer into a mapping, ignoring any column that does not exist.
pub fn from_ai(answer: &str, t: &Table) -> Option<Mapping> {
    let start = answer.find('{')?;
    let end = answer.rfind('}')?;
    let v: Value = serde_json::from_str(&answer[start..=end]).ok()?;
    let width = t.rows.iter().map(Vec::len).max().unwrap_or(0);
    let get = |k: &str| {
        v.get(k)
            .and_then(Value::as_u64)
            .map(|n| n as usize)
            .filter(|n| *n < width)
    };
    let m = Mapping {
        header: header_row(t),
        company: get("company"),
        title: get("title"),
        location: get("location"),
        url: get("url"),
        description: get("description"),
        about_company: get("about_company"),
        pay: get("pay"),
    };
    m.complete().then_some(m)
}
