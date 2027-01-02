//! Spot headhunters and recruiting firms, and keep them in the Network list. A recruiter works
//! for a firm that fills jobs at other companies, so a note from one ("we will contact you if an
//! opportunity matches") is a person to know, not a job at the firm.

use ceevee_core::Result;
use ceevee_db::Db;

use crate::people::{self, NewPerson};

/// Well-known executive search and staffing firms, matched on the name with punctuation removed.
const KNOWN_FIRMS: &[&str] = &[
    "russell reynolds",
    "korn ferry",
    "heidrick struggles",
    "spencer stuart",
    "egon zehnder",
    "odgers berndtson",
    "boyden",
    "witt kieffer",
    "diversified search",
    "stanton chase",
    "robert half",
    "robert walters",
    "michael page",
    "page personnel",
    "hays",
    "randstad",
    "adecco",
    "manpowergroup",
    "manpower",
    "kelly services",
    "kforce",
    "teksystems",
    "insight global",
    "aerotek",
    "apex systems",
    "cybercoders",
    "motion recruitment",
    "harvey nash",
    "experis",
    "volt information",
    "hire talent",
    "beacon hill",
    "dice talent",
];

/// Email domains of those firms and a few more.
const KNOWN_DOMAINS: &[&str] = &[
    "russellreynolds.com",
    "kornferry.com",
    "heidrick.com",
    "spencerstuart.com",
    "egonzehnder.com",
    "odgersberndtson.com",
    "roberthalf.com",
    "robertwalters.com",
    "michaelpage.com",
    "hays.com",
    "randstadusa.com",
    "randstad.com",
    "adecco.com",
    "manpowergroup.com",
    "kellyservices.com",
    "kforce.com",
    "teksystems.com",
    "insightglobal.com",
    "aerotek.com",
    "cybercoders.com",
    "motionrecruitment.com",
    "experis.com",
    "beaconhillstaffing.com",
];

/// Words in a company name that say it places people.
const FIRM_WORDS: &[&str] = &[
    "executive search",
    "search partners",
    "search group",
    "search firm",
    "staffing",
    "recruiting",
    "recruitment",
    "headhunt",
    "talent solutions",
    "talent partners",
    "placement",
    "manpower",
];

/// Titles that say the sender is a recruiter.
const RECRUITER_TITLES: &[&str] = &[
    "recruiter",
    "headhunter",
    "executive search",
    "talent partner",
    "talent scout",
    "sourcer",
    "search consultant",
    "staffing consultant",
];

/// Phrases a placement firm writes. Two together are enough on their own.
const FIRM_PHRASES: &[&str] = &[
    "on behalf of our client",
    "our client is",
    "our client,",
    "retained search",
    "executive search firm",
    "staffing agency",
    "staffing firm",
    "recruiting firm",
    "recruitment agency",
    "contact you if an opportunity matches",
    "if a suitable opportunity",
    "we place candidates",
    "our candidates",
    "submit your resume to our client",
];

/// Why a sender or company was taken for a headhunter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    KnownFirm,
    FirmName,
    Title,
    Wording,
    /// The person moved it to Network themselves.
    Chosen,
}

impl Reason {
    pub fn describe(self) -> &'static str {
        match self {
            Self::KnownFirm => "a known search or staffing firm",
            Self::FirmName => "the firm's name says it places people",
            Self::Title => "the sender's title is recruiter",
            Self::Wording => "the email reads like a placement firm",
            Self::Chosen => "you moved it here from Applications",
        }
    }
}

fn plain(s: &str) -> String {
    let lower: String = s
        .to_lowercase()
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    lower.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn domain_matches(domain: &str, list: &[&str]) -> bool {
    let d = domain.trim().to_lowercase();
    list.iter()
        .any(|k| d == *k || d.ends_with(&format!(".{k}")))
}

const FIRM_SUFFIXES: &[&str] = &[
    "associates",
    "partners",
    "group",
    "international",
    "search",
    "consulting",
    "staffing",
    "solutions",
    "advisors",
    "llc",
    "inc",
    "llp",
    "ltd",
    "company",
    "services",
    "systems",
    "professionals",
    "talent",
    "recruiting",
];

/// The name of a well-known firm as the text writes it, with a suffix such as "Associates"
/// ("Russell Reynolds Associates"). For when an email names no company the usual way.
pub fn firm_in_text(text: &str) -> Option<String> {
    let lower = text.to_lowercase();
    // Only the firms whose plain name is a literal phrase can be found by position.
    for k in KNOWN_FIRMS
        .iter()
        .filter(|k| k.split(' ').count() > 1 || k.len() > 5)
    {
        let Some(i) = lower.find(k) else { continue };
        if !text.is_char_boundary(i) || !text.is_char_boundary(i + k.len()) {
            continue;
        }
        let mut name = text[i..i + k.len()].to_string();
        for w in text[i + k.len()..].split_whitespace().take(3) {
            let word = w.trim_matches(|c: char| !c.is_alphanumeric());
            let w = word.to_lowercase();
            if FIRM_SUFFIXES.contains(&w.as_str()) {
                name.push(' ');
                name.push_str(word);
            } else {
                break;
            }
        }
        return Some(name);
    }
    None
}

/// Is this a headhunter or recruiting firm? `firm` is the company name the email gives,
/// `domain` the sender's domain, `title` the sender's title if known, and `body` the email text.
pub fn classify(
    firm: Option<&str>,
    domain: Option<&str>,
    title: Option<&str>,
    body: &str,
) -> Option<Reason> {
    let name = firm.map(plain).unwrap_or_default();
    if domain.is_some_and(|d| domain_matches(d, KNOWN_DOMAINS)) {
        return Some(Reason::KnownFirm);
    }
    let padded = format!(" {name} ");
    if !name.is_empty()
        && KNOWN_FIRMS
            .iter()
            .any(|k| padded.contains(&format!(" {k} ")) || padded.starts_with(&format!(" {k} ")))
    {
        return Some(Reason::KnownFirm);
    }
    if FIRM_WORDS.iter().any(|w| name.contains(w)) {
        return Some(Reason::FirmName);
    }
    let t = title.map(plain).unwrap_or_default();
    if RECRUITER_TITLES.iter().any(|w| t.contains(w)) {
        return Some(Reason::Title);
    }
    let text = body.to_lowercase();
    let hits = FIRM_PHRASES.iter().filter(|p| text.contains(*p)).count();
    (hits >= 2).then_some(Reason::Wording)
}

/// Save a recruiter: their firm is marked as a recruiting firm, and they join the Network list
/// as a recruiter (found again, not duplicated, by email address or name). Returns the contact id.
pub async fn record(
    db: &Db,
    firm: Option<&str>,
    person_name: Option<&str>,
    email: Option<&str>,
    reason: Reason,
) -> Result<Option<i64>> {
    let firm = firm.map(str::trim).filter(|f| !f.is_empty());
    if let Some(f) = firm {
        let c = ceevee_search::companies::find_or_create(db, f).await?;
        sqlx::query("UPDATE company SET is_recruiting_firm = 1 WHERE id = ?")
            .bind(c.id)
            .execute(db.pool())
            .await
            .map_err(|e| ceevee_core::Error::Database(e.to_string()))?;
    }
    // A form-letter sender ("noreply-engage@...") is no person; the firm itself stands in.
    let name = person_name
        .map(str::trim)
        .filter(|n| !n.is_empty() && !n.contains('@'))
        .or(firm);
    let Some(name) = name else {
        return Ok(None);
    };
    let p = NewPerson {
        full_name: name.to_string(),
        email: email
            .map(str::to_string)
            .filter(|e| !e.to_lowercase().contains("noreply") && !e.contains("no-reply")),
        how_met: Some(format!("Recruiter email ({})", reason.describe())),
        tags: vec!["recruiter".into()],
        company: firm.map(str::to_string),
        title: Some("Recruiter".into()),
        ..Default::default()
    };
    let id = match people::find_match(db, &p).await? {
        Some(id) => id,
        None => people::add(db, &p, "email").await?,
    };
    people::set_recruiter(db, id, true).await?;
    Ok(Some(id))
}

/// Is this company a recruiting firm?
pub async fn is_firm(db: &Db, company: &str) -> Result<bool> {
    let key = ceevee_search::companies::normalize_name(company);
    for c in ceevee_search::companies::list(db).await? {
        if ceevee_search::companies::normalize_name(&c.name) == key {
            let f: i64 = sqlx::query_scalar("SELECT is_recruiting_firm FROM company WHERE id = ?")
                .bind(c.id)
                .fetch_one(db.pool())
                .await
                .map_err(|e| ceevee_core::Error::Database(e.to_string()))?;
            return Ok(f == 1);
        }
    }
    Ok(false)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn russell_reynolds_is_a_headhunter() {
        assert_eq!(
            classify(
                Some("Russell Reynolds Associates"),
                Some("russellreynolds.com"),
                None,
                ""
            ),
            Some(Reason::KnownFirm)
        );
        assert_eq!(
            classify(Some("Russell Reynolds Associates"), None, None, ""),
            Some(Reason::KnownFirm)
        );
    }

    #[test]
    fn a_known_firm_is_found_in_the_text() {
        assert_eq!(
            firm_in_text("Russell Reynolds Associates acknowledges receipt of your resume.")
                .as_deref(),
            Some("Russell Reynolds Associates")
        );
        assert_eq!(firm_in_text("Thanks for applying to Acme."), None);
    }

    #[test]
    fn firm_names_titles_and_wording_count() {
        assert_eq!(
            classify(Some("Orbit Staffing"), None, None, ""),
            Some(Reason::FirmName)
        );
        assert_eq!(
            classify(None, None, Some("Senior Recruiter"), ""),
            Some(Reason::Title)
        );
        let body = "We are retained search on behalf of our client, a bank.";
        assert_eq!(classify(None, None, None, body), Some(Reason::Wording));
    }

    #[test]
    fn an_employer_is_not_a_headhunter() {
        assert_eq!(
            classify(
                Some("Brightpath Health"),
                Some("brightpath.com"),
                None,
                "Thanks for applying to our team."
            ),
            None
        );
        // One phrase alone is not enough.
        assert_eq!(classify(None, None, None, "our client is great"), None);
        // "Hays" must be a whole word.
        assert_eq!(classify(Some("Haystack Labs"), None, None, ""), None);
    }

    #[tokio::test]
    async fn recording_marks_the_firm_and_adds_one_recruiter() {
        let db = Db::open_in_memory().await.unwrap();
        let a = record(
            &db,
            Some("Russell Reynolds Associates"),
            None,
            Some("noreply-engage@russellreynolds.com"),
            Reason::KnownFirm,
        )
        .await
        .unwrap()
        .unwrap();
        let b = record(
            &db,
            Some("Russell Reynolds Associates"),
            None,
            None,
            Reason::KnownFirm,
        )
        .await
        .unwrap()
        .unwrap();
        assert_eq!(a, b);
        assert!(is_firm(&db, "Russell Reynolds Associates").await.unwrap());
        let all = people::list(&db, None, None).await.unwrap();
        assert_eq!(all.len(), 1);
        assert!(all[0].is_recruiter);
        assert!(all[0].email.is_none());
    }
}
