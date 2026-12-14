//! Read the jobs out of a job alert email from Indeed or LinkedIn.
//!
//! These sites do not allow automated reading, so CeeVee never visits them. Instead the person turns
//! on the site's own "email me new jobs" alert, and CeeVee reads the mail that arrives in their inbox.
//! An alert lists each job as a link (the title) followed by the company and the place.
//!
//! The parser prefers returning nothing to returning a guess: a job needs a link on the site's own
//! domain, a title and a company.

use ceevee_search::postings::NewPosting;

use crate::parse::ParsedMail;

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
    /// The label stored as the posting's source.
    pub fn source(self) -> &'static str {
        match self {
            Self::Indeed => "email:indeed",
            Self::LinkedIn => "email:linkedin",
        }
    }
}

/// Which site sent this alert, from the sender's address.
pub fn site_of(mail: &ParsedMail) -> Option<Site> {
    let d = mail.from_domain()?;
    let is = |root: &str| d == root || d.ends_with(&format!(".{root}"));
    if is("indeed.com") {
        Some(Site::Indeed)
    } else if is("linkedin.com") {
        Some(Site::LinkedIn)
    } else {
        None
    }
}

/// Words on a button or footer link, which are never a job title.
const NOT_A_TITLE: &[&str] = &[
    "view job",
    "view jobs",
    "view all jobs",
    "view all",
    "see all jobs",
    "see all",
    "see more jobs",
    "see more",
    "apply",
    "apply now",
    "easily apply",
    "quick apply",
    "view",
    "unsubscribe",
    "manage alerts",
    "manage your alerts",
    "edit alert",
    "edit this alert",
    "job alert",
    "job alerts",
    "help",
    "privacy policy",
    "terms",
    "linkedin",
    "indeed",
];

fn plausible_title(t: &str) -> bool {
    let l = t.to_lowercase();
    t.len() >= 3 && t.len() <= 140 && !NOT_A_TITLE.contains(&l.as_str()) && !l.starts_with("http")
}

/// Decode the few character references that appear in alert mail.
fn unescape(s: &str) -> String {
    s.replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&#x27;", "'")
        .replace("&middot;", "\u{b7}")
        .replace("&#183;", "\u{b7}")
}

fn squash(s: &str) -> String {
    unescape(s).split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The text nodes of an HTML fragment, in order, with tags removed and empty ones dropped.
fn text_nodes(html: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => {
                in_tag = true;
                let t = squash(&cur);
                if !t.is_empty() {
                    out.push(t);
                }
                cur.clear();
            }
            '>' if in_tag => in_tag = false,
            _ if !in_tag => cur.push(c),
            _ => {}
        }
    }
    let t = squash(&cur);
    if !t.is_empty() {
        out.push(t);
    }
    out
}

/// One `<a href>` in an HTML document: its address, its visible text, and the text that follows it.
struct Anchor {
    href: String,
    text: String,
    after: Vec<String>,
}

fn anchors(html: &str) -> Vec<Anchor> {
    let lower = html.to_ascii_lowercase();
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(i) = lower[from..].find("<a ") {
        let start = from + i;
        let Some(tag_end) = lower[start..].find('>').map(|j| start + j) else {
            break;
        };
        let tag = &html[start..tag_end];
        let href = tag.to_ascii_lowercase().find("href=").and_then(|h| {
            let rest = &tag[h + 5..];
            let q = rest.chars().next()?;
            if q == '"' || q == '\'' {
                let r = &rest[1..];
                Some(unescape(&r[..r.find(q)?]))
            } else {
                Some(unescape(rest.split_whitespace().next()?))
            }
        });
        let close = lower[tag_end..]
            .find("</a>")
            .map_or(html.len(), |j| tag_end + j);
        let text = squash(&text_nodes(&html[tag_end + 1..close]).join(" "));
        // The text after the link, up to the next link, is where the company and place are.
        let next = lower[close..]
            .find("<a ")
            .map_or(html.len(), |j| (close + j).min(close + 900));
        let after = text_nodes(&html[(close + 4).min(html.len())..next]);
        if let Some(href) = href {
            out.push(Anchor { href, text, after });
        }
        from = close.max(tag_end);
    }
    out
}

/// The posting address for a link on `site`, in its plain form, or `None` when the link is not a job.
fn job_url(site: Site, href: &str) -> Option<String> {
    let lower = href.to_lowercase();
    match site {
        Site::LinkedIn => {
            let i = lower.find("/jobs/view/")?;
            let host_ok = lower.contains("linkedin.com");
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
            (host_ok && id.len() >= 6).then(|| format!("https://www.linkedin.com/jobs/view/{id}"))
        }
        Site::Indeed => {
            if !lower.contains("indeed.com") {
                return None;
            }
            let q = lower.split_once('?')?.1;
            let jk = q
                .split(['&', '#'])
                .find_map(|kv| kv.strip_prefix("jk="))
                .filter(|v| v.len() >= 8 && v.chars().all(|c| c.is_ascii_hexdigit()))?;
            Some(format!("https://www.indeed.com/viewjob?jk={jk}"))
        }
    }
}

/// Split "Acme · Boston, MA" or "Acme - Boston, MA" into company and place.
fn company_and_place(nodes: &[String]) -> (Option<String>, Option<String>) {
    let mut it = nodes
        .iter()
        .filter(|n| !NOT_A_TITLE.contains(&n.to_lowercase().as_str()) && n.len() <= 120);
    let Some(first) = it.next() else {
        return (None, None);
    };
    for sep in [" \u{b7} ", " - ", " \u{2013} ", " | "] {
        if let Some((c, p)) = first.split_once(sep) {
            return (Some(c.trim().to_string()), Some(p.trim().to_string()));
        }
    }
    let place = it
        .next()
        .filter(|p| !p.starts_with('$') && !p.to_lowercase().starts_with("apply"))
        .cloned();
    (Some(first.clone()), place)
}

/// The jobs in an alert email from `site`. Empty when nothing in it reads as a job.
pub fn parse_alert(site: Site, mail: &ParsedMail) -> Vec<NewPosting> {
    let mut jobs: Vec<NewPosting> = Vec::new();
    fn add(
        jobs: &mut Vec<NewPosting>,
        site: Site,
        url: String,
        title: String,
        company: String,
        place: Option<String>,
    ) {
        if jobs.iter().any(|j| j.url == url) || !plausible_title(&title) {
            return;
        }
        jobs.push(NewPosting {
            source: site.source().into(),
            url,
            company,
            title,
            location: place.filter(|p| !p.is_empty()),
            ..Default::default()
        });
    }
    if let Some(html) = &mail.html {
        for a in anchors(html) {
            let Some(url) = job_url(site, &a.href) else {
                continue;
            };
            if let (title, (Some(company), place)) = (a.text.clone(), company_and_place(&a.after)) {
                add(&mut jobs, site, url, title, company, place);
            }
        }
    }
    if jobs.is_empty() {
        // Plain text: the title, company and place on the three lines above each job link.
        let lines: Vec<&str> = mail.body.lines().map(str::trim).collect();
        for (i, l) in lines.iter().enumerate() {
            let Some(start) = l.find("http") else {
                continue;
            };
            let href = l[start..].split_whitespace().next().unwrap_or("");
            let Some(url) = job_url(site, href) else {
                continue;
            };
            let above: Vec<&str> = lines[..i]
                .iter()
                .rev()
                .copied()
                .filter(|s| !s.is_empty())
                .take(3)
                .collect();
            if above.len() == 3 {
                add(
                    &mut jobs,
                    site,
                    url,
                    above[2].to_string(),
                    above[1].to_string(),
                    Some(above[0].to_string()),
                );
            }
        }
    }
    jobs
}

#[cfg(test)]
mod tests;
