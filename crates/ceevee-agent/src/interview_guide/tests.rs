use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ceevee_ai::backend::{GenerateRequest, LlmBackend};
use ceevee_ai::cloud::news::{Article, NewsError, NewsKind, NewsStory};
use ceevee_profile::repo::{Basics, Entry as Job};
use ceevee_search::sources::FetchFuture;
use serde_json::json;

use super::people::Entry;
use super::*;

const NOW: &str = "2027-01-05T09:00:00Z";
const TODAY: &str = "2027-01-05";

/// Answers each task by name, and remembers which were asked.
struct Scripted {
    answers: Arc<Mutex<Vec<(&'static str, String)>>>,
    asked: Arc<Mutex<Vec<(String, String)>>>,
}
impl LlmBackend for Scripted {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn unload(&mut self) {}
    fn is_loaded(&self) -> bool {
        true
    }
    fn generate(
        &mut self,
        req: &GenerateRequest,
        _cancel: &AtomicBool,
        _on_token: &mut dyn FnMut(&str),
    ) -> Result<String> {
        let task = req.task.clone().unwrap();
        let all = self.answers.lock().unwrap();
        let found = all.iter().rfind(|(t, _)| *t == task).map(|(_, a)| a);
        self.asked.lock().unwrap().push((task, req.prompt.clone()));
        found.cloned().ok_or(Error::Other("no answer".into()))
    }
}

struct NoWeb;
impl Fetcher for NoWeb {
    fn get(&self, _url: String) -> FetchFuture {
        Box::pin(async { Err(Error::Other("offline".into())) })
    }
}

struct Model {
    worker: ModelWorker,
    answers: Arc<Mutex<Vec<(&'static str, String)>>>,
    asked: Arc<Mutex<Vec<(String, String)>>>,
}
impl Model {
    fn new() -> Self {
        let answers = Arc::new(Mutex::new(vec![
            (
                "interview_guide",
                guide_answer("Why do you want to join Orbit Labs?"),
            ),
            (
                "interview_process",
                process_answer(&[
                    ("Dana Reed", "Director of Product"),
                    ("Luis Ortega", ""),
                    ("Bill Gates", "Founder"),
                ]),
            ),
            ("interview_asks", asks_answer()),
            ("interview_about", about_answer(true)),
            ("interview_news", news_answer()),
        ]));
        let asked = Arc::default();
        let worker = ModelWorker::spawn(
            Scripted {
                answers: Arc::clone(&answers),
                asked: Arc::clone(&asked),
            },
            Duration::from_secs(60),
        );
        Self {
            worker,
            answers,
            asked,
        }
    }
    fn answer(&self, task: &'static str, text: String) {
        self.answers.lock().unwrap().push((task, text));
    }
    /// The tasks asked since the last look.
    fn tasks(&self) -> Vec<String> {
        let mut asked = self.asked.lock().unwrap();
        std::mem::take(&mut *asked)
            .into_iter()
            .map(|a| a.0)
            .collect()
    }
}

/// A website the fake model is told to describe.
struct OrbitWeb;
impl Fetcher for OrbitWeb {
    fn get(&self, url: String) -> FetchFuture {
        Box::pin(async move {
            Ok(match url.as_str() {
                "https://orbitlabs.com/" => {
                    "<p>Orbit Labs makes a scheduling app for clinics.</p>\
                     <a href='/about'>About us</a><a href='/press'>Press</a>"
                }
                "https://orbitlabs.com/about" => "<p>We are 85 people based in Denver.</p>",
                _ => return Err(Error::Other("404".into())),
            }
            .into())
        })
    }
}

fn about_answer(same: bool) -> String {
    json!({
        "posting_business": "Not said",
        "website_business": "a scheduling app for clinics",
        "website_is": if same { "this_company" } else { "another_business" },
        "summary": "Orbit Labs makes a scheduling app for clinics. It has raised $40 million. We love our customers.",
        "facts": [
            {"kind": "size", "text": "About 85 people work there.", "quote": "We are 85 people"},
            {"kind": "size", "text": "85 people.", "quote": "We are 85 people"},
            {"kind": "location", "text": "Based in Denver.", "quote": "based in Denver"},
            {"kind": "history", "text": "Founded long ago.", "quote": "founded in a garage"},
            {"kind": "products", "text": "A scheduling app used by 900 clinics.", "quote": "a scheduling app"},
            {"kind": "history", "text": "It has 85 founders.", "quote": "a scheduling app"},
            {"kind": "customers", "text": "Denver clinics use it.", "quote": "based in Denver"}
        ]
    })
    .to_string()
}

fn news_answer() -> String {
    json!({"lines": [
        {"story": 1, "say": "Ask what the Austin office changes for the product team."},
        {"story": 1, "say": "Ask about it again."},
        {"story": 2, "say": "Mention that revenue grew 400 percent."},
        {"story": 7, "say": "Ask about nothing."}
    ]})
    .to_string()
}

/// Answers with these stories, or fails, and remembers what it was asked for.
struct Wire {
    stories: std::result::Result<Vec<NewsStory>, NewsError>,
    asked: Mutex<Vec<(String, String)>>,
}
impl news::NewsSource for Wire {
    fn stories<'a>(
        &'a self,
        name: &'a str,
        website: &'a str,
    ) -> Pin<Box<dyn Future<Output = std::result::Result<Vec<NewsStory>, NewsError>> + Send + 'a>>
    {
        self.asked
            .lock()
            .unwrap()
            .push((name.into(), website.into()));
        let stories = self.stories.clone();
        Box::pin(async move { stories })
    }
}
type Turn = tokio::sync::Mutex<()>;
fn wire(stories: std::result::Result<Vec<NewsStory>, NewsError>) -> Wire {
    Wire {
        stories,
        asked: Mutex::default(),
    }
}
fn news_story(headline: &str, url: &str) -> NewsStory {
    NewsStory {
        headline: headline.into(),
        summary: "It says so.".into(),
        date: "2027-01-02".into(),
        kind: NewsKind::Growth,
        sources: vec![Article {
            url: url.into(),
            ..Article::default()
        }],
    }
}

fn guide_answer(first: &str) -> String {
    json!({
        "opening": "I built the reports that 40 depots use every day.",
        "stories": [
            {"fact": 1, "title": "Reports for the depots", "tell": "Say who used them and what changed."},
            {"fact": 1, "title": "Again", "tell": ""},
            {"fact": 9, "title": "Not there", "tell": ""},
            {"fact": 2, "title": "Faster reports", "tell": "You saved the company $5 million a year."}
        ],
        "questions": [
            {"question": format!("1. {first}"), "why": "To see if you know them.", "fact": 0},
            {"question": "How have you used SQL in your work?", "why": "It is in the posting.", "fact": 2},
            {"question": "Tell me about a time you disagreed with someone.", "why": "How you work.", "fact": 0},
            {"question": "What did you learn when you led the team at Netflix?", "why": "Made up.", "fact": 0},
            {"question": "How do you decide what to build first?", "why": "It is the job.", "fact": 1}
        ]
    })
    .to_string()
}

fn process_answer(people: &[(&str, &str)]) -> String {
    let people: Vec<_> = people
        .iter()
        .map(|(n, r)| json!({"name": n, "role": r}))
        .collect();
    json!({
        "steps": [
            {"name": "Recruiter call", "detail": "A first call.", "stage": "done", "source": "email", "quote": "a recruiter call"},
            {"name": "Panel interview", "detail": "A 60 minute call with the team.", "stage": "next", "source": "email", "quote": "60 minute video call"},
            {"name": "Take-home task", "detail": "It takes 8 hours.", "stage": "later", "source": "website", "quote": "please build a rocket"}
        ],
        "interviewers": people,
        "format": "Video call, 60 minutes"
    })
    .to_string()
}

fn asks_answer() -> String {
    json!({"asks": [
        {"person": "Dana Reed", "question": "What should this person get done first?", "why": "Shows what matters."},
        {"person": "luis ortega", "question": "How do engineers and product decide together?", "why": "Shows how they work."},
        {"person": "Nobody Known", "question": "Who are you to be asked this?", "why": ""},
        {"person": "", "question": "What do you like about working here?", "why": "Shows the mood."}
    ]})
    .to_string()
}

/// An application at Orbit Labs with an interview booked, and an email about it.
async fn an_interview(db: &Db) -> i64 {
    profile::set_basics(
        db,
        &Basics {
            full_name: "Maria Lopez".into(),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    profile::add_entry(
        db,
        &Job {
            id: None,
            kind: EntryKind::Experience,
            title: "Senior Analyst".into(),
            organization: Some("Northfield Logistics".into()),
            location: None,
            start_date: Some("2021-03".into()),
            end_date: None,
            bullets: vec![
                "Built Tableau dashboards used by 40 depots".into(),
                "Cut report preparation from two days to four hours with SQL".into(),
            ],
        },
    )
    .await
    .unwrap();
    let id = tracking::add_manual(db, "Orbit Labs", "Product Manager", Status::Interview, NOW)
        .await
        .unwrap()
        .id;
    tracking::set_next_interview(db, id, Some("2027-01-12T10:00"))
        .await
        .unwrap();
    an_email(
        db,
        id,
        "Hi Maria, thanks for a recruiter call today. Next is a 60 minute video call with Dana Reed, \
         Director of Product, and Luis Ortega.",
        "2027-01-04T10:00:00Z",
    )
    .await;
    id
}

async fn an_email(db: &Db, application: i64, body: &str, at: &str) {
    sqlx::query("INSERT OR IGNORE INTO mail_account (id, provider, address) VALUES (1, 'imap', 'me@x.test')")
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query(
        "INSERT INTO email_message (account_id, message_id, direction, subject, from_name, from_addr, received_at, body, application_id) \
         VALUES (1, ?, 'in', 'Interview', 'Priya Shah', 'priya@orbit.test', ?, ?, ?)",
    )
    .bind(at)
    .bind(at)
    .bind(body)
    .bind(application)
    .execute(db.pool())
    .await
    .unwrap();
}

async fn make_now(db: &Db, m: &Model, id: i64, fresh: bool) -> bool {
    make(db, &m.worker, &NoWeb, id, fresh, NOW).await.unwrap()
}

#[tokio::test]
async fn a_guide_holds_only_what_can_be_checked() {
    let db = Db::open_in_memory().await.unwrap();
    let id = an_interview(&db).await;
    let m = Model::new();
    assert!(!view(&db, id).await.unwrap().ready);
    assert!(make_now(&db, &m, id, false).await);
    let g = view(&db, id).await.unwrap();
    assert!(g.ready);
    assert_eq!(g.company, "Orbit Labs");
    assert_eq!(g.format, "Video call, 60 minutes");
    assert_eq!(
        g.opening,
        "I built the reports that 40 depots use every day."
    );

    // Each story is a real line of the resume, told once. An invented figure is left out.
    assert_eq!(g.stories.len(), 2);
    assert_eq!(
        g.stories[0].fact.job,
        "Senior Analyst, Northfield Logistics"
    );
    assert_eq!(g.stories[0].fact.years, "2021 to now");
    assert_eq!(g.stories[1].tell, "");

    // The question about a job they never had is gone, and list numbers are off.
    let asked: Vec<&str> = g.questions.iter().map(|q| q.question.as_str()).collect();
    assert_eq!(asked[0], "Why do you want to join Orbit Labs?");
    assert_eq!(asked.len(), 4);
    assert_eq!(g.questions[1].story, "Faster reports");
    assert_eq!(g.questions[0].fact, None);

    // Quoted steps say where they were read. The one nobody wrote is a guess without its claim.
    let steps: Vec<_> = g.steps.iter().map(|s| (s.stage, s.source)).collect();
    assert_eq!(
        steps,
        [
            (Stage::Done, Source::Email),
            (Stage::Next, Source::Email),
            (Stage::Later, Source::Guess)
        ]
    );
    assert_eq!(g.steps[2].detail, "");
    assert_eq!(g.steps[2].quote, "");

    // Both interviewers in the email are listed with their own questions. The invented one is not.
    let names: Vec<&str> = g.people.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Dana Reed", "Luis Ortega"]);
    assert_eq!(g.people[0].role, "Director of Product");
    assert_eq!(g.people[1].asks.len(), 1);
    assert_eq!(g.asks.len(), 1);

    // The page for the day has a section for each person, and prints.
    let titles: Vec<&str> = g.day.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(
        titles,
        [
            "About Orbit Labs",
            "Who you will meet",
            "Say this early",
            "Stories to tell",
            "Likely questions",
            "Ask Dana Reed",
            "Ask Luis Ortega",
            "Ask anyone"
        ]
    );
    let sheet = day::sheet(&g);
    assert_eq!(
        sheet.when,
        "Tuesday, January 12 at 10:00. Video call, 60 minutes"
    );
    let pdf = ceevee_docs::day::pdf(&sheet, ceevee_docs::render::Paper::UsLetter).unwrap();
    assert!(pdf.starts_with(b"%PDF"));

    // Nothing changed, so nothing is made again.
    m.tasks();
    assert!(!is_stale(&db, id).await.unwrap());
    assert!(!make_now(&db, &m, id, false).await);
    assert!(m.tasks().is_empty());
}

#[tokio::test]
async fn about_the_company_says_only_what_its_pages_say() {
    let db = Db::open_in_memory().await.unwrap();
    let id = an_interview(&db).await;
    let m = Model::new();
    let web = |fresh| make(&db, &m.worker, &OrbitWeb, id, fresh, NOW);
    web(false).await.unwrap();
    let g = view(&db, id).await.unwrap();
    assert_eq!(
        g.about.summary,
        "Orbit Labs makes a scheduling app for clinics."
    );
    let facts: Vec<_> = g.about.facts.iter().map(|f| f.text.as_str()).collect();
    assert_eq!(facts, ["About 85 people work there.", "Based in Denver."]);
    assert_eq!(g.about.facts[0].url, "https://orbitlabs.com/about");
    assert_eq!(g.about.site, "https://orbitlabs.com/");
    assert_eq!(g.about.press, "https://orbitlabs.com/press");
    assert!(g.about.guessed);
    assert_eq!(g.day[0].title, "About Orbit Labs");

    // The guessed website is another company's: nothing from it is kept.
    m.answer("interview_about", about_answer(false));
    m.tasks();
    web(true).await.unwrap();
    assert_eq!(
        m.tasks().iter().filter(|t| *t == "interview_about").count(),
        2
    );
    let about = view(&db, id).await.unwrap().about;
    assert_eq!((about.site.as_str(), about.press.as_str()), ("", ""));
    assert!(about.facts.is_empty());

    // The person gives the right one: only that part is written again, and it is trusted.
    set_site(&db, id, "orbitlabs.com").await.unwrap();
    assert_eq!(due(&db, TODAY).await.unwrap(), [id]);
    web(false).await.unwrap();
    assert_eq!(m.tasks(), ["interview_about"]);
    let about = view(&db, id).await.unwrap().about;
    assert_eq!(about.site, "https://orbitlabs.com/");
    assert!(!about.guessed && about.facts.len() == 2);
}

#[tokio::test]
async fn news_is_kept_with_a_line_for_each_story_that_says_only_what_it_says() {
    let db = Db::open_in_memory().await.unwrap();
    let id = an_interview(&db).await;
    let m = Model::new();
    make(&db, &m.worker, &OrbitWeb, id, false, NOW)
        .await
        .unwrap();
    let w = wire(Ok(vec![
        news_story("Orbit Labs opens in Austin", "https://a.example/1"),
        news_story("Orbit Labs has a good year", "https://a.example/2"),
        news_story("Not a link", "javascript:alert(1)"),
    ]));
    news::look_up(&db, &Turn::default(), Some(&m.worker), &w, id, true, TODAY)
        .await
        .unwrap();
    // Only the company's name and website are asked about.
    assert_eq!(
        *w.asked.lock().unwrap(),
        [("Orbit Labs".into(), "https://orbitlabs.com/".into())]
    );
    let g = view(&db, id).await.unwrap();
    let said: Vec<_> = g.news.items.iter().map(|n| n.say.as_str()).collect();
    assert_eq!(
        said,
        [
            "Ask what the Austin office changes for the product team.",
            ""
        ]
    );
    assert_eq!(g.made_at, NOW);
    let day = g
        .day
        .iter()
        .find(|s| s.title == "News to bring up")
        .unwrap();
    assert_eq!(day.lines.len(), 2);

    // A failed lookup and a guide made again leave the news as it was.
    let off = wire(Err(NewsError::NotNow));
    assert!(news::look_up(
        &db,
        &Turn::default(),
        Some(&m.worker),
        &off,
        id,
        true,
        "2027-01-06"
    )
    .await
    .is_err());
    make(&db, &m.worker, &OrbitWeb, id, true, NOW)
        .await
        .unwrap();
    assert_eq!(view(&db, id).await.unwrap().news, g.news);

    // Without a model the stories still show.
    news::look_up(&db, &Turn::default(), None, &w, id, true, TODAY)
        .await
        .unwrap();
    let news = view(&db, id).await.unwrap().news;
    assert_eq!(news.items.len(), 2);
    assert_eq!(news.items[0].say, "");
}

#[tokio::test]
async fn news_comes_by_itself_and_is_fresh_the_day_before() {
    let db = Db::open_in_memory().await.unwrap();
    let id = an_interview(&db).await;
    let m = Model::new();
    let due = |day: &'static str| news::due(&db, day);
    make(&db, &m.worker, &OrbitWeb, id, false, NOW)
        .await
        .unwrap();
    news::set_on(&db, false).await.unwrap();
    assert!(due(TODAY).await.unwrap().is_empty());
    news::set_on(&db, true).await.unwrap();
    assert_eq!(due(TODAY).await.unwrap(), [id]);

    // Once now and once the day before.
    let w = wire(Ok(vec![news_story("Orbit news", "https://a.example/1")]));
    let turn = Turn::default();
    let look = |asked, day: &'static str| news::look_up(&db, &turn, None, &w, id, asked, day);
    look(false, TODAY).await.unwrap();
    assert!(due("2027-01-08").await.unwrap().is_empty());
    assert_eq!(due("2027-01-11").await.unwrap(), [id]);
    look(false, "2027-01-11").await.unwrap();
    assert!(due("2027-01-11").await.unwrap().is_empty());
    assert!(due("2027-01-12").await.unwrap().is_empty());
    assert!(due("2027-01-13").await.unwrap().is_empty());

    // Switched off, the guide goes without the news it had.
    assert_eq!(view(&db, id).await.unwrap().news.items.len(), 1);
    news::set_on(&db, false).await.unwrap();
    assert!(view(&db, id).await.unwrap().news.items.is_empty());
    news::set_on(&db, true).await.unwrap();

    // The person corrects the website: the old news is hidden and looked up again.
    set_site(&db, id, "orbit.example").await.unwrap();
    struct Other;
    impl Fetcher for Other {
        fn get(&self, _url: String) -> FetchFuture {
            Box::pin(async { Ok("<p>Orbit makes maps for hikers.</p>".into()) })
        }
    }
    make(&db, &m.worker, &Other, id, false, NOW).await.unwrap();
    assert!(view(&db, id).await.unwrap().news.items.is_empty());
    assert_eq!(due("2027-01-11").await.unwrap(), [id]);
    look(false, "2027-01-11").await.unwrap();

    // A job found in an email is looked up by itself only once the person has asked.
    sqlx::query("UPDATE application SET origin = 'email'")
        .execute(db.pool())
        .await
        .unwrap();
    look(false, "2027-01-02").await.unwrap();
    assert!(due("2027-01-11").await.unwrap().is_empty());
    assert!(view(&db, id).await.unwrap().news.can_ask);
    look(true, "2027-01-02").await.unwrap();
    assert!(!view(&db, id).await.unwrap().news.can_ask);
    assert_eq!(due("2027-01-11").await.unwrap(), [id]);
}

#[tokio::test]
async fn a_new_email_rereads_the_process_and_leaves_the_questions() {
    let db = Db::open_in_memory().await.unwrap();
    let id = an_interview(&db).await;
    let m = Model::new();
    make_now(&db, &m, id, false).await;
    m.tasks();
    an_email(&db, id, "Mei Tan will join too.", "2027-01-05T08:00:00Z").await;
    m.answer("interview_process", process_answer(&[("Mei Tan", "")]));
    assert_eq!(due(&db, TODAY).await.unwrap(), [id]);
    make_now(&db, &m, id, false).await;
    assert_eq!(m.tasks(), ["interview_process", "interview_asks"]);
    // The same interview, so the people already named stay.
    assert_eq!(people::list(&db, id).await.unwrap().len(), 3);
    assert!(due(&db, TODAY).await.unwrap().is_empty());

    // The next round names other people.
    tracking::set_next_interview(&db, id, Some("2027-01-20T10:00"))
        .await
        .unwrap();
    make_now(&db, &m, id, false).await;
    let left = people::list(&db, id).await.unwrap();
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].name, "Mei Tan");
}

#[tokio::test]
async fn the_persons_own_list_of_people_wins() {
    let db = Db::open_in_memory().await.unwrap();
    let id = an_interview(&db).await;
    let m = Model::new();
    make_now(&db, &m, id, false).await;
    m.tasks();
    let was = people::list(&db, id).await.unwrap();
    let entry = |id: Option<i64>, name: &str, role: &str| Entry {
        id: id.map(|i| i as u32),
        name: name.into(),
        role: role.into(),
    };
    // Dana stays as she was, Luis is taken off, Mei is added and an empty row is ignored.
    let now = people::set(
        &db,
        id,
        &[
            entry(Some(was[0].id), "Dana Reed", "Director of Product"),
            entry(None, " Mei   Tan ", "Designer"),
            entry(None, " ", "Someone"),
        ],
    )
    .await
    .unwrap();
    assert_eq!(now.len(), 2);
    assert!(now[0].from_email && !now[1].from_email);
    assert_eq!(now[1].name, "Mei Tan");
    make_now(&db, &m, id, false).await;
    assert_eq!(m.tasks(), ["interview_asks"], "only what to ask changes");
    // Reading the same email again does not bring Luis back.
    make_now(&db, &m, id, true).await;
    assert_eq!(people::list(&db, id).await.unwrap(), now);
}

#[tokio::test]
async fn making_it_again_keeps_the_questions_already_answered() {
    let db = Db::open_in_memory().await.unwrap();
    let id = an_interview(&db).await;
    let m = Model::new();
    make_now(&db, &m, id, false).await;
    let q = "Why do you want to join Orbit Labs?";
    practice::keep_answer(&db, id, q, "I use it every day.", Some("Say more."))
        .await
        .unwrap();
    m.answer(
        "interview_guide",
        guide_answer("What makes this role right for you?"),
    );
    make_now(&db, &m, id, true).await;
    let g = view(&db, id).await.unwrap();
    assert_eq!(g.questions[0].question, q);
    assert_eq!(g.questions[0].answer, "I use it every day.");
    assert_eq!(g.questions[0].feedback, "Say more.");
    assert_eq!(
        g.questions[1].question,
        "What makes this role right for you?"
    );
    assert_eq!(g.questions.len(), 5);
}

#[tokio::test]
async fn only_live_interviews_get_a_guide_by_themselves() {
    let db = Db::open_in_memory().await.unwrap();
    let id = an_interview(&db).await;
    let add = |name: &'static str, status, now: &'static str| {
        let db = &db;
        async move {
            tracking::add_manual(db, name, "Analyst", status, now)
                .await
                .unwrap()
                .id
        }
    };
    let undated = add("Acme", Status::Interview, NOW).await;
    let old = add("Globex", Status::Interview, "2026-10-01T09:00:00Z").await;
    sqlx::query("UPDATE application SET created_at = '2026-10-01T09:00:00Z' WHERE id = ?")
        .bind(old)
        .execute(db.pool())
        .await
        .unwrap();
    add("Hooli", Status::Sent, NOW).await;
    let closed = add("Umbrella", Status::Rejected, NOW).await;
    tracking::set_next_interview(&db, closed, Some("2027-01-08T10:00"))
        .await
        .unwrap();
    assert_eq!(due(&db, TODAY).await.unwrap(), [id, undated]);
}

#[test]
fn text_is_compared_whatever_its_punctuation() {
    assert_eq!(check::plain(" Dana  O'Reed, "), "dana o reed");
}

/// What the local model got wrong when it was tried on real wording.
#[test]
fn slips_of_the_model_are_not_shown() {
    use super::check::{asks, process, Texts};
    let written = serde_json::from_value(json!({
        "steps": [
            {"name": "Confirm interview date", "detail": "", "stage": "done", "source": "email", "quote": "Your interview is on January 12"},
            {"name": "Panel interview", "detail": "", "stage": "next", "source": "email", "quote": "a panel interview on January 12"},
        ],
        "interviewers": [{"name": "Talent Team", "role": ""}, {"name": "Founder", "role": "Founder"}],
        "format": "Video call, 45 minutes"
    }))
    .unwrap();
    let texts = Texts {
        emails: "From Talent Team: Your interview is on January 12. It is a panel interview on January 12 with our Founder.",
        posting: "",
        website: "",
    };
    let p = process(written, &texts, &[], true);
    assert_eq!(p.steps.len(), 1);
    assert_eq!(p.steps[0].name, "Panel interview");
    assert!(p.people.is_empty());
    assert_eq!(p.format, "", "nobody said how or how long");

    let ask = |person: &str, question: &str, why: &str| Ask {
        person: person.into(),
        question: question.into(),
        why: why.into(),
    };
    let out = asks(
        vec![
            ask("Dana Reed", "Can you describe a time you used SQL?", ""),
            ask(
                "Luis Ortega",
                "How do you plan work?",
                "Tests how the candidate plans.",
            ),
            ask("", "What is hard here?", "Tells you what to expect."),
        ],
        &["Dana Reed", "Luis Ortega"],
        &["SQL"],
    );
    assert!(out.iter().all(|a| !a.question.contains("describe a time")));
    for name in ["Dana Reed", "Luis Ortega"] {
        assert!(
            out.iter().any(|a| a.person == name),
            "{name} has a question"
        );
    }

    let out = asks(vec![ask("nobody", "What is hard here?", "")], &[], &[]);
    assert_eq!((out.len(), out[0].person.as_str()), (1, ""));

    let written = serde_json::from_value(json!({
        "steps": [{"name": "Phone screen", "detail": "I will be interviewing you on Zoom.", "stage": "next", "source": "email", "quote": "I will be interviewing you on Zoom"}],
        "interviewers": [], "format": ""
    }))
    .unwrap();
    let texts = Texts {
        emails: "I will be interviewing you on Zoom.",
        posting: "",
        website: "",
    };
    let p = process(written, &texts, &[], true);
    assert_eq!(
        (p.steps[0].name.as_str(), p.steps[0].detail.as_str()),
        ("Interview", "")
    );

    let fact = Fact {
        text: "Redesigned the checkout page".into(),
        job: "Marketing coordinator, Bluebonnet Foods".into(),
        years: String::new(),
    };
    let written = serde_json::from_value(json!({
        "opening": "",
        "stories": [{"fact": 1, "title": "Checkout page", "tell": "I redesigned it, which reduced cart abandonment."}],
        "questions": [{"question": "Why this job?", "why": "I have taken courses in it.", "fact": 0}]
    }))
    .unwrap();
    let history = "Redesigned the checkout page";
    let list = [fact];
    let g = super::check::guide(written, &list, history, "");
    assert_eq!(g.stories[0].tell, "", "it claims a result nobody gave");
    assert_eq!(g.questions[0].why, "");

    let opening = |text: &str, list: &[Fact]| {
        let written = serde_json::from_value(json!({
            "opening": text, "stories": [], "questions": []
        }))
        .unwrap();
        let posting = "Junior Product Designer at Orbit Labs. Requirements: user interviews.";
        super::check::guide(written, list, history, posting).opening
    };
    assert_eq!(
        opening("I have experience with user interviews.", &list),
        ""
    );
    assert_ne!(opening("I redesigned the checkout page.", &list), "");
    assert_eq!(opening("I redesigned the checkout page.", &[]), "");
}
