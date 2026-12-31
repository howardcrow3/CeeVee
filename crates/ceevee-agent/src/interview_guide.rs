//! The interview guide: when an interview comes up, CeeVee puts together how the company's process
//! goes, who the person will meet, likely questions, stories from their own resume and what to ask
//! each interviewer, with what the company does.
//!
//! The model writes it and code checks it ([`check`]): a step says where it was read only when the
//! words are really there, an interviewer's name must be in an email, and a story always points at
//! a line of the person's own work history. The guide has four parts, and only the part whose
//! information changed is made again, so a new email does not replace the questions someone is
//! practicing.

use ceevee_ai::task::{run, INTERVIEW_ASKS, INTERVIEW_GUIDE, INTERVIEW_PROCESS};
use ceevee_ai::{ModelWorker, Priority};
use ceevee_core::{Error, Result};
use ceevee_db::Db;
use ceevee_docs::practice;
use ceevee_profile::repo::{self as profile, EntryKind};
use ceevee_search::sources::Fetcher;
use ceevee_search::tracking::{self, Application, Status};
use ceevee_search::{companies, hiring, postings};
use serde::{Deserialize, Serialize};
use specta::Type;
use sqlx::Row;

pub mod about;
pub mod check;
pub mod day;
pub mod news;
pub mod people;

use about::About;
use news::{News, NewsView};
use people::Person;

/// Text given to the model, in characters, so that a long posting or thread fits its window.
const POSTING_CHARS: usize = 6_000;
const EMAIL_CHARS: usize = 7_000;
const ONE_EMAIL_CHARS: usize = 1_800;
const FACTS_CHARS: usize = 5_000;
/// More people than this in one interview get the questions that fit anyone.
const PEOPLE_ASKED: usize = 6;
/// How many questions a guide has, unless the person answered more.
const QUESTIONS: usize = 5;
/// An interview with no known date still gets a guide while something happened this recently.
const RECENT_DAYS: i64 = 30;

fn db_err(e: sqlx::Error) -> Error {
    Error::Database(e.to_string())
}

/// One line of the person's own work history.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Fact {
    pub text: String,
    /// `Senior Analyst, Northfield Logistics`.
    pub job: String,
    /// `2021 to now`, or empty when the profile has no dates.
    pub years: String,
}

/// Something to tell in the interview.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Story {
    pub title: String,
    /// How to tell it for this job. May be empty; the fact always stands.
    pub tell: String,
    pub fact: Fact,
}

/// A question to expect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Question {
    pub question: String,
    pub why: String,
    /// The line of the person's history that answers it best.
    pub fact: Option<Fact>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Done,
    Next,
    Later,
}

/// Where a step of the process was read.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Source {
    Email,
    Posting,
    Website,
    /// Nobody said so: it is only usual for this kind of job.
    Guess,
}

/// One step of the hiring process.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Step {
    pub name: String,
    pub detail: String,
    pub stage: Stage,
    pub source: Source,
    /// The words that say so. Empty for a guess.
    pub quote: String,
}

/// Something for the person to ask.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Ask {
    /// The interviewer it is for, or empty when it fits anyone.
    pub person: String,
    pub question: String,
    pub why: String,
}

/// The guide as it is kept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Guide {
    pub opening: String,
    pub stories: Vec<Story>,
    pub questions: Vec<Question>,
    pub steps: Vec<Step>,
    /// How the interview is held, such as "Video call, 45 minutes". Empty when nobody said.
    pub format: String,
    /// The page of the company's website that the steps were read from, if any.
    pub website: String,
    pub asks: Vec<Ask>,
    pub about: About,
    pub news: News,
}

/// What each part was made from. A part is out of date when this differs from now.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Inputs {
    questions: String,
    about: String,
    process: String,
    asks: String,
    /// The interview the process was read for, to notice a new round.
    interview_at: String,
}

/// Everything known about one application that a guide is made from.
struct Facts {
    app: Application,
    title: String,
    company: String,
    company_id: Option<i64>,
    posting: String,
    starts: Vec<String>,
    /// Emails from the employer and to them, oldest first, for the model.
    emails: String,
    /// The employer's own words only, to check names and quotes against.
    from_employer: String,
    emails_mark: String,
}

impl Facts {
    async fn read(db: &Db, id: i64) -> Result<Self> {
        let app = tracking::get(db, id).await?;
        let posting = match app.posting_id {
            Some(p) => postings::get(db, p).await.ok(),
            None => None,
        };
        let company_id = app
            .company_id
            .or(posting.as_ref().and_then(|p| p.company_id));
        let company = match company_id {
            Some(c) => companies::get(db, c).await.ok().map(|c| c.name),
            None => None,
        }
        .unwrap_or_default();
        let title = posting
            .as_ref()
            .map_or_else(|| "Application".to_string(), |p| p.title.clone());
        let mut text = title.clone();
        if !company.is_empty() {
            text.push_str(&format!("\nCompany: {company}"));
        }
        if let Some(p) = &posting {
            if let Some(l) = &p.location {
                text.push_str(&format!("\nLocation: {l}"));
            }
            if let Some(b) = &p.body {
                text.push_str(&format!("\n{b}"));
            }
        }
        let starts = match company_id {
            Some(c) => web_addresses(db, c).await?,
            None => Vec::new(),
        };
        let mail = tracking::emails(db, id).await?;
        let mut from_employer = String::new();
        let mut parts: Vec<String> = Vec::new();
        for m in &mail {
            let who = if m.direction == "out" {
                "the candidate"
            } else {
                from_employer.push_str(&format!("{}\n{}\n{}\n", m.from, m.subject, m.body));
                m.from.as_str()
            };
            let day = m.received_at.as_deref().unwrap_or("").get(..10);
            parts.push(format!(
                "From {who} on {}:\nSubject: {}\n{}",
                day.unwrap_or("an unknown day"),
                m.subject,
                cut(&m.body, ONE_EMAIL_CHARS)
            ));
        }
        // The newest emails matter most, so old ones are left out first.
        let mut emails = String::new();
        for p in parts.iter().rev() {
            if emails.chars().count() + p.chars().count() > EMAIL_CHARS {
                break;
            }
            emails = format!("{p}\n\n{emails}");
        }
        let last = mail.last().and_then(|m| m.received_at.clone());
        Ok(Self {
            title,
            company,
            company_id,
            posting: cut(&text, POSTING_CHARS),
            starts,
            emails: or_none(&emails),
            from_employer,
            emails_mark: format!("{}:{}", mail.len(), last.unwrap_or_default()),
            app,
        })
    }

    fn interview_at(&self) -> &str {
        self.app.next_interview_at.as_deref().unwrap_or("")
    }

    fn inputs(&self, people: &[Person]) -> Inputs {
        let about = format!(
            "{}|{}|{}",
            self.app.posting_id.unwrap_or(0),
            self.title,
            self.posting.chars().count()
        );
        let met: Vec<String> = people
            .iter()
            .take(PEOPLE_ASKED)
            .map(|p| format!("{} ({})", p.name, p.role))
            .collect();
        Inputs {
            process: format!("{about}|{}|{}", self.interview_at(), self.emails_mark),
            asks: format!("{about}|{}", met.join("; ")),
            interview_at: self.interview_at().to_string(),
            about: format!("{about}|{}|{}", self.company, self.starts.join(" ")),
            questions: about,
        }
    }
}

/// The company's careers page and website, when known.
async fn web_addresses(db: &Db, company: i64) -> Result<Vec<String>> {
    let row = sqlx::query("SELECT careers_url, website FROM company WHERE id = ?")
        .bind(company)
        .fetch_optional(db.pool())
        .await
        .map_err(db_err)?;
    let Some(row) = row else {
        return Ok(Vec::new());
    };
    Ok(["careers_url", "website"]
        .iter()
        .filter_map(|c| row.get::<Option<String>, _>(*c))
        .map(|u| u.trim().to_string())
        .filter(|u| !u.is_empty())
        .map(|u| {
            if u.contains("://") {
                u
            } else {
                format!("https://{u}")
            }
        })
        .collect())
}

fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.trim().to_string();
    }
    text.chars().take(max).collect::<String>() + "…"
}

fn or_none(text: &str) -> String {
    if text.trim().is_empty() {
        "(nothing found)".into()
    } else {
        text.trim().to_string()
    }
}

/// The person's work history as single facts, newest job first as in the profile.
async fn history(db: &Db) -> Result<Vec<Fact>> {
    let mut out = Vec::new();
    let mut size = 0;
    for e in profile::list_entries(db, EntryKind::Experience).await? {
        let job = match e.organization.as_deref().map(str::trim) {
            Some(o) if !o.is_empty() => format!("{}, {o}", e.title),
            _ => e.title.clone(),
        };
        let year = |d: &Option<String>| d.as_deref().and_then(|d| d.get(..4)).map(String::from);
        let years = match (year(&e.start_date), year(&e.end_date)) {
            (Some(a), Some(b)) if a == b => a,
            (Some(a), Some(b)) => format!("{a} to {b}"),
            (Some(a), None) => format!("{a} to now"),
            _ => String::new(),
        };
        for b in e.bullets.iter().map(|b| b.trim()).filter(|b| !b.is_empty()) {
            size += b.chars().count() + job.chars().count();
            if size > FACTS_CHARS {
                return Ok(out);
            }
            out.push(Fact {
                text: b.to_string(),
                job: job.clone(),
                years: years.clone(),
            });
        }
    }
    Ok(out)
}

/// The kept guide and what it was made from.
async fn load(db: &Db, id: i64) -> Result<Option<(Guide, Inputs, String)>> {
    let row = sqlx::query(
        "SELECT content, inputs, made_at FROM interview_guide WHERE application_id = ?",
    )
    .bind(id)
    .fetch_optional(db.pool())
    .await
    .map_err(db_err)?;
    let Some(r) = row else { return Ok(None) };
    let bad = |e: serde_json::Error| Error::Other(format!("the guide could not be read: {e}"));
    Ok(Some((
        serde_json::from_str(r.get("content")).map_err(bad)?,
        serde_json::from_str(r.get("inputs")).map_err(bad)?,
        r.get("made_at"),
    )))
}

async fn save(db: &Db, id: i64, guide: &Guide, inputs: &Inputs, now: &str) -> Result<()> {
    let text = |r: serde_json::Result<String>| r.map_err(|e| Error::Other(e.to_string()));
    sqlx::query(
        "INSERT INTO interview_guide (application_id, content, inputs, made_at) VALUES (?, ?, ?, ?) \
         ON CONFLICT(application_id) DO UPDATE SET content = excluded.content, \
         inputs = excluded.inputs, made_at = excluded.made_at",
    )
    .bind(id)
    .bind(text(serde_json::to_string(guide))?)
    .bind(text(serde_json::to_string(inputs))?)
    .bind(now)
    .execute(db.pool())
    .await
    .map_err(db_err)?;
    Ok(())
}

/// Whether some part of the guide is missing or out of date.
pub async fn is_stale(db: &Db, id: i64) -> Result<bool> {
    let now = Facts::read(db, id)
        .await?
        .inputs(&people::list(db, id).await?);
    Ok(load(db, id).await?.is_none_or(|(_, had, _)| had != now))
}

/// Applications whose guide CeeVee should make or bring up to date by itself.
/// `today` is `YYYY-MM-DD`. The soonest interview comes first.
pub async fn due(db: &Db, today: &str) -> Result<Vec<i64>> {
    let mut out = Vec::new();
    for (_, _, a) in coming(db, today).await? {
        if is_stale(db, a.id).await? {
            out.push(a.id);
        }
    }
    Ok(out)
}

/// Applications with an interview coming, or at the interview stage where something happened
/// lately, each with whether its time is unknown or past, and that time. The soonest comes first.
async fn coming(db: &Db, today: &str) -> Result<Vec<(bool, String, Application)>> {
    let mut found = Vec::new();
    for a in tracking::list(db, &tracking::Filter::default()).await? {
        if a.status.is_closed() {
            continue;
        }
        let at = a.next_interview_at.clone().unwrap_or_default();
        let coming = at.get(..10).is_some_and(|d| d >= today);
        if !coming {
            if a.status != Status::Interview {
                continue;
            }
            let (_, _, last) = tracking::provenance(db, a.id, &a.created_at).await;
            if days_between(&last, today).is_none_or(|d| d > RECENT_DAYS) {
                continue;
            }
        }
        found.push((!coming, at, a));
    }
    found.sort_by(|x, y| (x.0, &x.1, x.2.id).cmp(&(y.0, &y.1, y.2.id)));
    Ok(found)
}

/// Whole days from one date (or time) to another, by their dates.
fn days_between(from: &str, to: &str) -> Option<i64> {
    let day = |s: &str| chrono::NaiveDate::parse_from_str(s.get(..10)?, "%Y-%m-%d").ok();
    Some((day(to)? - day(from)?).num_days())
}

#[derive(Deserialize)]
pub(crate) struct WrittenGuide {
    opening: String,
    stories: Vec<WrittenStory>,
    questions: Vec<WrittenQuestion>,
}
#[derive(Deserialize)]
pub(crate) struct WrittenStory {
    fact: i64,
    title: String,
    tell: String,
}
#[derive(Deserialize)]
pub(crate) struct WrittenQuestion {
    question: String,
    why: String,
    fact: i64,
}
#[derive(Deserialize)]
pub(crate) struct WrittenProcess {
    steps: Vec<Step>,
    interviewers: Vec<WrittenPerson>,
    format: String,
}
#[derive(Deserialize)]
pub(crate) struct WrittenPerson {
    name: String,
    role: String,
}
#[derive(Deserialize)]
struct WrittenAsks {
    asks: Vec<Ask>,
}

/// Make the parts of the guide that are missing or out of date, or all of it when `fresh`. Each
/// part is kept as soon as it is ready. Returns whether anything was made.
pub async fn make(
    db: &Db,
    worker: &ModelWorker,
    fetcher: &dyn Fetcher,
    id: i64,
    fresh: bool,
    now: &str,
) -> Result<bool> {
    let facts = Facts::read(db, id).await?;
    let known = load(db, id).await?;
    let (mut guide, mut had) = match known {
        Some((g, i, _)) => (g, i),
        None => (Guide::default(), Inputs::default()),
    };
    if fresh {
        had = Inputs {
            interview_at: had.interview_at,
            ..Inputs::default()
        };
    }
    let want = facts.inputs(&[]);
    let priority = if fresh {
        Priority::Interactive
    } else {
        Priority::Background
    };
    let mut made = false;

    if had.questions != want.questions {
        write_questions(db, worker, priority, &facts, &mut guide).await?;
        had.questions = want.questions;
        save(db, id, &guide, &had, now).await?;
        made = true;
    }
    if had.about != want.about {
        guide.about = about::write(db, worker, fetcher, priority, &facts).await?;
        had.about = want.about;
        save(db, id, &guide, &had, now).await?;
        made = true;
    }
    if had.process != want.process {
        let new_round = had.interview_at != want.interview_at;
        read_process(db, worker, fetcher, priority, &facts, new_round, &mut guide).await?;
        had.process = want.process;
        had.interview_at = want.interview_at;
        save(db, id, &guide, &had, now).await?;
        made = true;
    }
    // Read again here, because reading the emails may have found people.
    let met = people::list(db, id).await?;
    let want = facts.inputs(&met).asks;
    if had.asks != want {
        guide.asks = write_asks(worker, priority, &facts, &met).await?;
        had.asks = want;
        save(db, id, &guide, &had, now).await?;
        made = true;
    }
    Ok(made)
}

async fn write_questions(
    db: &Db,
    worker: &ModelWorker,
    priority: Priority,
    facts: &Facts,
    guide: &mut Guide,
) -> Result<()> {
    let about = profile::profile_text(db).await?;
    let list = history(db).await?;
    let numbered: Vec<String> = list
        .iter()
        .enumerate()
        .map(|(n, f)| format!("{}. {} ({})", n + 1, f.text, f.job))
        .collect();
    // The facts already hold the work history, so the profile adds only who they are and skills.
    let short = short_profile(db).await?;
    let facts_text = if numbered.is_empty() {
        "(none)".to_string()
    } else {
        numbered.join("\n")
    };
    let vars = [
        ("profile", short.as_str()),
        ("facts", facts_text.as_str()),
        ("posting", facts.posting.as_str()),
    ];
    let out = run::<WrittenGuide>(worker, &INTERVIEW_GUIDE, &vars, priority).await?;
    let written = check::guide(out.value, &list, &about, &facts.posting);
    let answered: Vec<String> = practice::notes(db, facts.app.id)
        .await?
        .into_iter()
        .map(|n| check::plain(&n.question))
        .collect();
    let kept: Vec<Question> = std::mem::take(&mut guide.questions)
        .into_iter()
        .filter(|q| answered.contains(&check::plain(&q.question)))
        .collect();
    guide.questions = check::together(kept, written.questions, QUESTIONS);
    guide.stories = written.stories;
    guide.opening = written.opening;
    Ok(())
}

/// The name, summary and skills, without the work history.
async fn short_profile(db: &Db) -> Result<String> {
    let b = profile::get_basics(db).await?;
    let skills = profile::list_skills(db).await?.join(", ");
    let summary = b.summary.unwrap_or_default();
    Ok(cut(
        &format!("{}\n{summary}\nSkills: {skills}", b.full_name),
        2_500,
    ))
}

async fn read_process(
    db: &Db,
    worker: &ModelWorker,
    fetcher: &dyn Fetcher,
    priority: Priority,
    facts: &Facts,
    new_round: bool,
    guide: &mut Guide,
) -> Result<()> {
    // The careers page first, then the website, which may have been found by its name.
    let mut starts = facts.starts.clone();
    if !guide.about.site.is_empty() && !starts.contains(&guide.about.site) {
        starts.push(guide.about.site.clone());
    }
    let page = hiring::find(fetcher, &starts).await;
    let website = page.as_ref().map(|p| p.text.as_str()).unwrap_or("");
    let me = profile::get_basics(db).await?.full_name;
    let standing = match facts.interview_at() {
        "" => format!("Status: {}", facts.app.status.as_str()),
        at => format!("Interview booked for {}", at.replace('T', " at ")),
    };
    let vars = [
        ("candidate", me.as_str()),
        ("standing", standing.as_str()),
        ("emails", facts.emails.as_str()),
        ("posting", facts.posting.as_str()),
        ("website", &or_none(website)),
    ];
    let out = run::<WrittenProcess>(worker, &INTERVIEW_PROCESS, &vars, priority).await?;
    let read = check::process(
        out.value,
        &check::Texts {
            emails: &facts.from_employer,
            posting: &facts.posting,
            website,
        },
        &[&me, &facts.company],
        facts.app.applied_at.is_some(),
    );
    people::found(db, facts.app.id, &read.people, new_round).await?;
    let from_site = read.steps.iter().any(|s| s.source == Source::Website);
    guide.website = page
        .filter(|_| from_site)
        .map(|p| p.url)
        .unwrap_or_default();
    guide.steps = read.steps;
    guide.format = read.format;
    Ok(())
}

async fn write_asks(
    worker: &ModelWorker,
    priority: Priority,
    facts: &Facts,
    met: &[Person],
) -> Result<Vec<Ask>> {
    let met = &met[..met.len().min(PEOPLE_ASKED)];
    let lines: Vec<String> = met
        .iter()
        .map(|p| match p.role.as_str() {
            "" => p.name.clone(),
            r => format!("{}, {r}", p.name),
        })
        .collect();
    let people = if lines.is_empty() {
        "(nobody is known yet)".to_string()
    } else {
        lines.join("\n")
    };
    let vars = [
        ("people", people.as_str()),
        ("posting", facts.posting.as_str()),
    ];
    let out = run::<WrittenAsks>(worker, &INTERVIEW_ASKS, &vars, priority).await?;
    let names: Vec<&str> = met.iter().map(|p| p.name.as_str()).collect();
    Ok(check::asks(
        out.value.asks,
        &names,
        &[&people, &facts.posting],
    ))
}

/// The posting's text for an application, for feedback on an answer.
pub async fn posting_text(db: &Db, id: i64) -> Result<String> {
    Ok(Facts::read(db, id).await?.posting)
}

/// A question with what the person wrote.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct QuestionLine {
    pub question: String,
    pub why: String,
    pub fact: Option<Fact>,
    /// The title of the story that tells this fact, when there is one.
    pub story: String,
    pub answer: String,
    pub feedback: String,
}

/// Someone the person will meet, with what to ask them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct GuidePerson {
    pub id: u32,
    pub name: String,
    pub role: String,
    pub from_email: bool,
    pub asks: Vec<Ask>,
}

/// The guide as the screen shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct GuideView {
    pub id: u32,
    /// The job this is for, when CeeVee has the posting.
    pub job: Option<u32>,
    pub title: String,
    pub company: String,
    /// What the company does. Its website may be known before the rest is written.
    pub about: About,
    pub news: NewsView,
    /// `YYYY-MM-DDTHH:MM` as the email gave it, or empty.
    pub interview_at: String,
    /// The guide has been made at least once.
    pub ready: bool,
    pub made_at: String,
    pub format: String,
    pub opening: String,
    pub website: String,
    pub steps: Vec<Step>,
    pub questions: Vec<QuestionLine>,
    pub stories: Vec<Story>,
    pub people: Vec<GuidePerson>,
    /// Questions that fit any interviewer.
    pub asks: Vec<Ask>,
    /// The one page for the day.
    pub day: Vec<day::DaySection>,
}

pub async fn view(db: &Db, id: i64) -> Result<GuideView> {
    let facts = Facts::read(db, id).await?;
    let (guide, _, made_at) = load(db, id).await?.unwrap_or_default();
    let notes = practice::notes(db, id).await?;
    let questions = guide
        .questions
        .into_iter()
        .map(|q| {
            let key = check::plain(&q.question);
            let note = notes.iter().rfind(|n| check::plain(&n.question) == key);
            let story = guide
                .stories
                .iter()
                .find(|s| Some(&s.fact) == q.fact.as_ref())
                .map(|s| s.title.clone());
            QuestionLine {
                question: q.question,
                why: q.why,
                fact: q.fact,
                story: story.unwrap_or_default(),
                answer: note.map(|n| n.answer.clone()).unwrap_or_default(),
                feedback: note.map(|n| n.feedback.clone()).unwrap_or_default(),
            }
        })
        .collect();
    let asks_for = |name: &str| -> Vec<Ask> {
        let same = |a: &&Ask| check::plain(&a.person) == check::plain(name);
        guide.asks.iter().filter(same).cloned().collect()
    };
    let people = people::list(db, id)
        .await?
        .into_iter()
        .map(|p| GuidePerson {
            id: p.id as u32,
            asks: asks_for(&p.name),
            name: p.name,
            role: p.role,
            from_email: p.from_email,
        })
        .collect();
    let now = news::Now {
        company: &facts.company,
        site: &guide.about.site,
    };
    let news = news::view(db, &facts.app, guide.news, now).await?;
    let mut view = GuideView {
        news,
        id: id as u32,
        job: facts.app.posting_id.map(|p| p as u32),
        interview_at: facts.interview_at().to_string(),
        title: facts.title,
        company: facts.company,
        about: guide.about,
        ready: !made_at.is_empty(),
        made_at,
        format: guide.format,
        opening: guide.opening,
        website: guide.website,
        steps: guide.steps,
        questions,
        stories: guide.stories,
        people,
        asks: asks_for(""),
        day: Vec::new(),
    };
    view.day = day::sections(&view);
    Ok(view)
}

/// Keep the company's website as the person gives it, for every guide about that company. The part
/// about the company is then out of date and is written again.
pub async fn set_site(db: &Db, id: i64, address: &str) -> Result<()> {
    let company = Facts::read(db, id).await?.company_id;
    let company =
        company.ok_or_else(|| Error::Invalid("CeeVee does not know the company.".into()))?;
    companies::set_website(db, company, address).await
}

/// The applications that have a guide.
pub async fn ready(db: &Db) -> Result<Vec<i64>> {
    sqlx::query_scalar("SELECT application_id FROM interview_guide ORDER BY application_id")
        .fetch_all(db.pool())
        .await
        .map_err(db_err)
}

#[cfg(test)]
mod tests;
