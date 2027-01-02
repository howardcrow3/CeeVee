//! What the company does, for the guide: a short summary, a few facts with the page each was read
//! on, and links to its website and press page. Nothing is said that is not in the posting or on
//! the website.

use ceevee_ai::task::{run, INTERVIEW_ABOUT};
use ceevee_ai::{ModelWorker, Priority};
use ceevee_core::Result;
use ceevee_db::Db;
use ceevee_docs::fact_guard;
use ceevee_search::about::{self as site, Found};
use ceevee_search::sources::Fetcher;
use serde::{Deserialize, Serialize};
use specta::Type;

use super::check::{any_word, has, plain};
use super::{cut, or_none, Facts, POSTING_CHARS};

const FACTS: usize = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum FactKind {
    Products,
    Customers,
    Size,
    Location,
    History,
}

/// Something worth knowing about the company.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct CompanyFact {
    pub kind: FactKind,
    pub text: String,
    /// The words that say so.
    pub quote: String,
    /// The page of their website it was read on. Empty when it was read in the posting.
    pub url: String,
}

/// About the company, as it is kept and shown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct About {
    pub summary: String,
    pub facts: Vec<CompanyFact>,
    /// Their website, when it could be read.
    pub site: String,
    /// The website is only a likely one for the company's name.
    pub guessed: bool,
    /// Their press or news page, when there is one.
    pub press: String,
}

#[derive(Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub(super) enum WebsiteIs {
    ThisCompany,
    AnotherBusiness,
    NoWebsite,
}
#[derive(Deserialize)]
pub(super) struct Written {
    pub posting_business: String,
    pub website_business: String,
    pub website_is: WebsiteIs,
    pub summary: String,
    pub facts: Vec<CompanyFactWritten>,
}
#[derive(Deserialize)]
pub(super) struct CompanyFactWritten {
    pub kind: FactKind,
    pub text: String,
    pub quote: String,
}

pub(super) async fn write(
    db: &Db,
    worker: &ModelWorker,
    fetcher: &dyn Fetcher,
    priority: Priority,
    facts: &Facts,
) -> Result<About> {
    let Some(company) = facts.company_id.filter(|_| !facts.company.is_empty()) else {
        return Ok(About::default());
    };
    let sites = site::sites(db, company, &facts.company, &facts.posting).await?;
    let mut found = site::read(fetcher, &sites, &facts.company)
        .await
        .unwrap_or_default();
    let mut written = ask(worker, priority, facts, &found).await?;
    if found.guessed && another_business(&written, &facts.company) {
        // Another company's website: start again with the posting alone.
        found = Found::default();
        written = ask(worker, priority, facts, &found).await?;
    }
    Ok(checked(written, found, &facts.posting))
}

async fn ask(
    worker: &ModelWorker,
    priority: Priority,
    facts: &Facts,
    found: &Found,
) -> Result<Written> {
    let vars = [
        ("company", facts.company.as_str()),
        ("posting", &cut(&facts.posting, POSTING_CHARS)),
        ("home", &or_none(&found.home)),
        ("about", &or_none(&found.about)),
    ];
    Ok(run::<Written>(worker, &INTERVIEW_ABOUT, &vars, priority)
        .await?
        .value)
}

/// The website is about a different business. A small model is quick to say so, so what it wrote
/// the two do must have nothing in common either.
fn another_business(w: &Written, company: &str) -> bool {
    const ANY_TRADE: [&str; 7] = [
        "business",
        "company",
        "customers",
        "makes",
        "provides",
        "services",
        "their",
    ];
    let name = plain(company);
    let trade = |s: &str| -> Vec<String> {
        plain(s)
            .split(' ')
            .filter(|w| w.len() > 4 && !ANY_TRADE.contains(w) && !any_word(&name, &[w]))
            // "robot" and "robots" are the same.
            .map(|w| w.trim_end_matches('s').to_string())
            .collect()
    };
    let site = trade(&w.website_business);
    w.website_is == WebsiteIs::AnotherBusiness
        && !trade(&w.posting_business).iter().any(|t| site.contains(t))
}

/// Written as if CeeVee were the company, or praise copied from its website.
fn speaks_for_it(text: &str) -> bool {
    any_word(text, &["we", "our", "ours"])
}

/// Keep only what the texts really say.
pub(super) fn checked(w: Written, found: Found, posting: &str) -> About {
    let texts = [
        (found.about.as_str(), found.about_url.as_str()),
        (found.home.as_str(), found.site.as_str()),
        (posting, ""),
    ];
    let all = texts.map(|t| t.0);
    let sound = |text: &str| !speaks_for_it(text) && fact_guard::check(text, &all).is_empty();
    let summary: String = w
        .summary
        .trim()
        .split_inclusive(". ")
        .filter(|s| sound(s))
        .collect();
    let mut facts: Vec<CompanyFact> = Vec::new();
    for f in w.facts {
        let text = f.text.trim();
        let words = f.quote.split_whitespace().count();
        let read = texts.iter().find(|t| words >= 2 && has(t.0, &f.quote));
        let Some((_, url)) = read else { continue };
        // A number has to be in the words given for it, not just somewhere on the page.
        let shown = !fact_guard::check(text, &[&f.quote])
            .iter()
            .any(|flag| flag.kind == fact_guard::FlagKind::Number);
        let repeats = facts
            .iter()
            .any(|o| o.kind == f.kind || plain(&o.quote) == plain(&f.quote));
        if text.is_empty() || !sound(text) || !shown || repeats {
            continue;
        }
        facts.push(CompanyFact {
            kind: f.kind,
            text: text.to_string(),
            quote: f.quote.trim().to_string(),
            url: (*url).to_string(),
        });
    }
    facts.truncate(FACTS);
    About {
        summary: summary.trim().to_string(),
        facts,
        site: found.site,
        guessed: found.guessed,
        press: found.press,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_website_is_dropped_only_for_another_trade() {
        let other = |posting: &str, site: &str, website_is| {
            let w = Written {
                posting_business: posting.into(),
                website_business: site.into(),
                website_is,
                summary: String::new(),
                facts: vec![],
            };
            another_business(&w, "Outreach Robotics")
        };
        let another = || WebsiteIs::AnotherBusiness;
        assert!(other(
            "Outreach makes software for sales teams",
            "Outreach prints invitations for churches",
            another()
        ));
        // The model was too quick: both are about the same thing.
        assert!(!other(
            "Services warehouse robots",
            "Builds robots that lift boxes in warehouses",
            another()
        ));
        assert!(!other("Not said", "Prints cards", WebsiteIs::ThisCompany));
    }
}
