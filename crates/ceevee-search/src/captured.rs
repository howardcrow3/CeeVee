//! Jobs that reached CeeVee without a board feed: read from a job alert email, or captured by the
//! browser extension while the person browsed a search page. They are stored like any other
//! posting, de-duplicated and scored against the person's job types.

use ceevee_core::Result;
use ceevee_db::Db;

use crate::categories;
use crate::postings::{self, Ingest, NewPosting};

/// A site whose alert emails are understood.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Site {
    Indeed,
    LinkedIn,
}

impl Site {
    pub fn name(self) -> &'static str {
        match self {
            Self::Indeed => "Indeed",
            Self::LinkedIn => "LinkedIn",
        }
    }
    pub fn domain(self) -> &'static str {
        match self {
            Self::Indeed => "indeed.com",
            Self::LinkedIn => "linkedin.com",
        }
    }
    /// The label stored as the posting's source.
    pub fn source(self) -> &'static str {
        match self {
            Self::Indeed => "email:indeed",
            Self::LinkedIn => "email:linkedin",
        }
    }
}

/// The posting address for a link on `site`, in its plain form, or `None` when the link is not a job.
pub fn job_url(site: Site, href: &str) -> Option<String> {
    let lower = href.trim().to_lowercase();
    // The link must really be on the site: its host, not a word in the path or query.
    let rest = lower
        .strip_prefix("https://")
        .or_else(|| lower.strip_prefix("http://"))?;
    let host = rest.split(['/', '?', '#']).next()?;
    let host = host.rsplit('@').next()?.split(':').next()?;
    let root = site.domain();
    if host != root && !host.ends_with(&format!(".{root}")) {
        return None;
    }
    match site {
        Site::LinkedIn => {
            let i = lower.find("/jobs/view/")?;
            let id: String = lower[i + "/jobs/view/".len()..]
                .chars()
                .skip_while(|c| !c.is_ascii_digit() && *c != '/')
                .take_while(char::is_ascii_digit)
                .collect();
            // Some links read /jobs/view/title-at-company-3912345678.
            let id = if id.is_empty() {
                let slug: String = lower[i + "/jobs/view/".len()..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '-')
                    .collect();
                slug.rsplit('-')
                    .next()
                    .filter(|s| s.len() >= 6 && s.chars().all(|c| c.is_ascii_digit()))?
                    .to_string()
            } else {
                id
            };
            (id.len() >= 6).then(|| format!("https://www.linkedin.com/jobs/view/{id}"))
        }
        Site::Indeed => {
            let q = lower.split_once('?')?.1;
            let jk = q
                .split(['&', '#'])
                .find_map(|kv| kv.strip_prefix("jk="))
                .filter(|v| v.len() >= 8 && v.chars().all(|c| c.is_ascii_hexdigit()))?;
            Some(format!("https://www.indeed.com/viewjob?jk={jk}"))
        }
    }
}

/// What storing a batch did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Stored {
    pub new: u32,
    pub duplicates: u32,
    pub blocked: u32,
    /// Every posting in the batch, new or already known, in order.
    pub ids: Vec<i64>,
}

/// Store these postings and score the new ones. `now` is ISO-8601 UTC.
pub async fn store(db: &Db, postings: &[NewPosting], now: &str) -> Result<Stored> {
    let mut out = Stored::default();
    for p in postings {
        match postings::ingest(db, p, now).await? {
            Ingest::New(id) => {
                categories::score_posting(db, id).await?;
                out.new += 1;
                out.ids.push(id);
            }
            Ingest::Duplicate(id) => {
                out.duplicates += 1;
                out.ids.push(id);
            }
            Ingest::Blocked => out.blocked += 1,
        }
    }
    Ok(out)
}

/// Job systems whose boards have no public feed. CeeVee cannot read them itself, so it takes the
/// listings the person sees while browsing their careers pages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoFeed {
    Icims,
    Jobvite,
    Taleo,
    SuccessFactors,
    Ukg,
    JazzHr,
    Paylocity,
    Adp,
    Oracle,
}

impl NoFeed {
    pub fn name(self) -> &'static str {
        match self {
            Self::Icims => "iCIMS",
            Self::Jobvite => "Jobvite",
            Self::Taleo => "Taleo",
            Self::SuccessFactors => "SuccessFactors",
            Self::Ukg => "UKG",
            Self::JazzHr => "JazzHR",
            Self::Paylocity => "Paylocity",
            Self::Adp => "ADP",
            Self::Oracle => "Oracle Recruiting",
        }
    }
    fn source(self) -> &'static str {
        match self {
            Self::Icims => "browser:icims",
            Self::Jobvite => "browser:jobvite",
            Self::Taleo => "browser:taleo",
            Self::SuccessFactors => "browser:successfactors",
            Self::Ukg => "browser:ukg",
            Self::JazzHr => "browser:jazzhr",
            Self::Paylocity => "browser:paylocity",
            Self::Adp => "browser:adp",
            Self::Oracle => "browser:oracle",
        }
    }
}

/// `(host, path, query pairs)` of a web address, or `None` for anything that is not http(s).
type UrlParts = (String, String, Vec<(String, String)>);

fn split_url(href: &str) -> Option<UrlParts> {
    let t = href.trim();
    let lower = t.to_lowercase();
    let off = if lower.starts_with("https://") {
        8
    } else if lower.starts_with("http://") {
        7
    } else {
        return None;
    };
    let rest = &t[off..];
    let rest = rest.split('#').next()?;
    let (hostpath, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (host, path) = hostpath.split_once('/').unwrap_or((hostpath, ""));
    let host = host.rsplit('@').next()?.split(':').next()?.to_lowercase();
    let q = query
        .split('&')
        .filter_map(|kv| kv.split_once('='))
        .map(|(k, v)| (k.to_lowercase(), v.to_string()))
        .collect();
    Some((host, format!("/{path}"), q))
}

/// The job system a web address belongs to, by its host alone (for a careers page link).
pub fn no_feed_system(href: &str) -> Option<NoFeed> {
    let (host, path, _) = split_url(href)?;
    let on = |d: &str| host == d || host.ends_with(&format!(".{d}"));
    let lp = path.to_lowercase();
    Some(if on("icims.com") {
        NoFeed::Icims
    } else if on("jobvite.com") {
        NoFeed::Jobvite
    } else if on("taleo.net") {
        NoFeed::Taleo
    } else if [
        "successfactors.com",
        "successfactors.eu",
        "sapsf.com",
        "sapsf.eu",
    ]
    .iter()
    .any(|d| on(d))
    {
        NoFeed::SuccessFactors
    } else if ["ultipro.com", "ultipro.ca", "ukg.com", "ukg.net"]
        .iter()
        .any(|d| on(d))
    {
        NoFeed::Ukg
    } else if on("applytojob.com") {
        NoFeed::JazzHr
    } else if on("paylocity.com") {
        NoFeed::Paylocity
    } else if on("adp.com") {
        NoFeed::Adp
    } else if on("oraclecloud.com") && lp.contains("candidateexperience") {
        NoFeed::Oracle
    } else {
        return None;
    })
}

/// A job posting link on one of the no-feed systems, in its plain form (tracking removed), or `None`
/// when the link is not a single job. Only the parts that identify the job are kept.
pub fn no_feed_job_url(href: &str) -> Option<(NoFeed, String)> {
    let sys = no_feed_system(href)?;
    let (host, path, q) = split_url(href)?;
    let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
    let lp = path.to_lowercase();
    let param = |k: &str| q.iter().find(|(n, _)| n == k).map(|(_, v)| v.as_str());
    let safe = |v: &str| {
        !v.is_empty()
            && v.len() <= 80
            && v.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | '~' | '%'))
    };
    let plain = |p: &str| format!("https://{host}{p}");
    let url = match sys {
        NoFeed::Icims => {
            let ok = segs.first().is_some_and(|s| s.eq_ignore_ascii_case("jobs"))
                && segs
                    .get(1)
                    .is_some_and(|s| s.len() >= 3 && s.chars().all(|c| c.is_ascii_digit()));
            ok.then(|| plain(&path))?
        }
        NoFeed::Jobvite => {
            let ok = segs.len() >= 3 && segs[1].eq_ignore_ascii_case("job") && safe(segs[2]);
            ok.then(|| plain(&path))?
        }
        NoFeed::Taleo => {
            let job = param("job").filter(|v| safe(v))?;
            lp.contains("jobdetail.ftl")
                .then(|| format!("{}?job={job}", plain(&path)))?
        }
        NoFeed::SuccessFactors => {
            let id = param("career_job_req_id").filter(|v| safe(v))?;
            let mut u = format!("{}?career_job_req_id={id}", plain(&path));
            if let Some(c) = param("career_company").filter(|v| safe(v)) {
                u.push_str(&format!("&career_company={c}"));
            }
            u
        }
        NoFeed::Ukg => {
            let id = param("opportunityid").filter(|v| safe(v))?;
            lp.contains("opportunitydetail")
                .then(|| format!("{}?opportunityId={id}", plain(&path)))?
        }
        NoFeed::JazzHr => {
            let ok = segs
                .first()
                .is_some_and(|s| s.eq_ignore_ascii_case("apply"))
                && segs.get(1).is_some_and(|s| safe(s));
            ok.then(|| plain(&path))?
        }
        NoFeed::Paylocity => {
            let ok = lp.contains("/recruiting/jobs/details/")
                && segs
                    .last()
                    .is_some_and(|s| s.chars().all(|c| c.is_ascii_digit()) && !s.is_empty());
            ok.then(|| plain(&path))?
        }
        NoFeed::Adp => {
            let keep: Vec<String> = ["jobid", "reqid", "ccid", "cid"]
                .iter()
                .filter_map(|k| param(k).filter(|v| safe(v)).map(|v| format!("{k}={v}")))
                .collect();
            if !keep
                .iter()
                .any(|k| k.starts_with("jobid=") || k.starts_with("reqid="))
            {
                return None;
            }
            format!("{}?{}", plain(&path), keep.join("&"))
        }
        NoFeed::Oracle => {
            let ok = lp.contains("/job/")
                && segs
                    .last()
                    .is_some_and(|s| s.chars().all(|c| c.is_ascii_digit()) && !s.is_empty());
            ok.then(|| plain(&path))?
        }
    };
    Some((sys, url))
}

/// A listing the browser extension read on a search page the person opened.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrowserJob {
    pub title: String,
    pub company: String,
    pub location: Option<String>,
    pub url: String,
}

/// The most listings accepted from one page.
pub const MAX_BROWSER_JOBS: usize = 100;

fn clip(s: &str, max: usize) -> String {
    s.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(max)
        .collect()
}

/// Turn what the extension sent into postings. Nothing from the browser is trusted: each link must
/// be a job on Indeed or LinkedIn (and is reduced to its plain form), each text is trimmed, and
/// anything without a title and a company is dropped.
pub fn from_browser(jobs: &[BrowserJob]) -> Vec<NewPosting> {
    let mut out: Vec<NewPosting> = Vec::new();
    for j in jobs.iter().take(MAX_BROWSER_JOBS) {
        let Some(site) = [Site::Indeed, Site::LinkedIn]
            .into_iter()
            .find_map(|s| {
                job_url(s, &j.url).map(|u| (s.source().trim_start_matches("email:").to_string(), u))
            })
            .or_else(|| {
                no_feed_job_url(&j.url)
                    .map(|(s, u)| (s.source().trim_start_matches("browser:").to_string(), u))
            })
        else {
            continue;
        };
        let (title, company) = (clip(&j.title, 140), clip(&j.company, 120));
        if title.is_empty() || company.is_empty() || out.iter().any(|p| p.url == site.1) {
            continue;
        }
        out.push(NewPosting {
            source: format!("browser:{}", site.0),
            url: site.1,
            company,
            title,
            location: j
                .location
                .as_deref()
                .map(|l| clip(l, 120))
                .filter(|l| !l.is_empty()),
            ..Default::default()
        });
    }
    out
}

#[cfg(test)]
mod tests;
