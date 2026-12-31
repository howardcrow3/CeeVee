//! The interview guide on the desktop: makes guides in the background when an interview comes up,
//! and holds the commands its page calls. What is in a guide is decided in
//! `ceevee_agent::interview_guide`.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ceevee_agent::interview_guide::{self as guide, news, people, GuideView};
use ceevee_agent::notifications::Kind;
use ceevee_ai::cloud::CloudClient;
use ceevee_db::Db;
use ceevee_docs::practice;
use ceevee_search::sources::{now_iso, HttpFetcher};
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, State};
use tokio::sync::{Mutex, Notify};

use crate::license_cmd::{require_write, Service};
use crate::models::Engine;
use crate::notifications::notify;

/// How often to look for an interview that needs a guide.
const REST: Duration = Duration::from_secs(60);
/// After a failure, such as no internet, wait this long before trying the same guide again.
const RETRY: Duration = Duration::from_secs(30 * 60);
/// After this many, try only once a day, so that what cannot be made does not run all day.
const TRIES: u32 = 3;
const DAY: Duration = Duration::from_secs(24 * 60 * 60);

/// The background work, shared with the commands.
#[derive(Default)]
pub struct Guides {
    wake: Notify,
    /// One guide is made at a time, by the background work or by the page.
    one: Mutex<()>,
    /// The application whose guide is being made now, or 0.
    making: AtomicU32,
}

/// What could not be made, how often it was tried and when last.
#[derive(Default)]
struct Failures(HashMap<i64, (u32, Instant)>);

impl Failures {
    fn wait(&self, id: i64) -> bool {
        self.0
            .get(&id)
            .is_some_and(|(n, at)| at.elapsed() < if *n >= TRIES { DAY } else { RETRY })
    }
    fn add(&mut self, id: i64) {
        let n = self.0.get(&id).map_or(0, |f| f.0) + 1;
        self.0.insert(id, (n, Instant::now()));
    }
}

fn e(err: impl std::fmt::Display) -> String {
    err.to_string()
}

fn today() -> String {
    chrono::Local::now().format("%Y-%m-%d").to_string()
}

/// Start the background work.
pub fn spawn(app: AppHandle, db: Db) {
    let shared = Arc::new(Guides::default());
    app.manage(shared.clone());
    tauri::async_runtime::spawn(async move {
        let mut failed = Failures::default();
        let mut no_news = Failures::default();
        loop {
            tokio::select! {
                () = shared.wake.notified() => {}
                () = tokio::time::sleep(REST) => {}
            }
            if let Some(lic) = app.try_state::<Arc<Service>>() {
                if require_write(&lic).await.is_err() {
                    continue;
                }
            }
            let due = match guide::due(&db, &today()).await {
                Ok(due) => due,
                Err(err) => {
                    tracing::warn!("interview guides: {err}");
                    continue;
                }
            };
            for id in due {
                if failed.wait(id) {
                    continue;
                }
                let first = guide::view(&db, id).await.is_ok_and(|g| !g.ready);
                match make(&app, &db, &shared, id, false).await {
                    Ok(_) => {
                        failed.0.remove(&id);
                        // The news comes with the guide, so it is there when the person opens it.
                        bring_news(&app, &db, &shared, &mut no_news).await;
                        if first {
                            tell(&app, &db, id).await;
                        }
                    }
                    Err(err) => {
                        tracing::warn!("the interview guide for {id} was not made: {err}");
                        failed.add(id);
                    }
                }
            }
            bring_news(&app, &db, &shared, &mut no_news).await;
        }
    });
}

/// Look up the news for the guides that need it.
async fn bring_news(app: &AppHandle, db: &Db, shared: &Guides, failed: &mut Failures) {
    for id in news::due(db, &today()).await.unwrap_or_default() {
        if failed.wait(id) {
            continue;
        }
        match look_up(app, db, shared, id, false).await {
            Ok(()) => {
                failed.0.remove(&id);
            }
            Err(err) => {
                tracing::warn!("no company news for the guide of {id}: {err}");
                failed.add(id);
            }
        }
    }
}

async fn tell(app: &AppHandle, db: &Db, id: i64) {
    let Ok(g) = guide::view(db, id).await else {
        return;
    };
    let title = if g.company.is_empty() {
        "Your interview guide is ready".to_string()
    } else {
        format!("Your interview guide for {} is ready", g.company)
    };
    let body = "Open Applications to see who you will meet, likely questions and what to ask.";
    notify(app, db, Kind::InterviewReminder, &title, body).await;
}

async fn make(
    app: &AppHandle,
    db: &Db,
    shared: &Guides,
    id: i64,
    fresh: bool,
) -> Result<bool, String> {
    let _one = shared.one.lock().await;
    // The page and the background work can both ask; the second has nothing left to do.
    if !fresh && !guide::is_stale(db, id).await.map_err(e)? {
        return Ok(false);
    }
    shared.making.store(id as u32, Ordering::Relaxed);
    let made = async {
        let engine = app.state::<Arc<Engine>>().inner().clone();
        let worker = crate::ai_cmd::worker(app, &engine).await?;
        let web = HttpFetcher::new().map_err(e)?;
        guide::make(db, &worker, &web, id, fresh, &now_iso())
            .await
            .map_err(e)
    }
    .await;
    shared.making.store(0, Ordering::Relaxed);
    made
}

/// Look up the company's news for a guide. Without a model the stories are kept as they are.
async fn look_up(
    app: &AppHandle,
    db: &Db,
    shared: &Guides,
    id: i64,
    asked: bool,
) -> Result<(), String> {
    let _one = shared.one.lock().await;
    let engine = app.state::<Arc<Engine>>().inner().clone();
    let worker = crate::ai_cmd::worker(app, &engine).await.ok();
    let source = app.state::<Arc<CloudClient>>().inner().clone();
    news::look_up(db, worker.as_ref(), source.as_ref(), id, asked, &today())
        .await
        .map_err(e)
}

/// A guide with whether it is being made or brought up to date right now.
#[derive(Debug, Clone, Serialize, Type)]
pub struct InterviewGuide {
    pub guide: GuideView,
    pub making: bool,
}

/// The interview guide of an application: the process, the people, likely questions with your
/// answers, your stories and what to ask.
#[tauri::command]
#[specta::specta]
pub async fn interview_guide(
    db: State<'_, Db>,
    guides: State<'_, Arc<Guides>>,
    id: u32,
) -> Result<InterviewGuide, String> {
    Ok(InterviewGuide {
        guide: guide::view(&db, i64::from(id)).await.map_err(e)?,
        making: guides.making.load(Ordering::Relaxed) == id,
    })
}

/// The applications that have an interview guide.
#[tauri::command]
#[specta::specta]
pub async fn interview_guides(db: State<'_, Db>) -> Result<Vec<u32>, String> {
    let ids = guide::ready(&db).await.map_err(e)?;
    Ok(ids.into_iter().map(|i| i as u32).collect())
}

/// Make the interview guide of an application, or all of it again when `fresh`. Questions you
/// answered and people you added stay.
#[tauri::command]
#[specta::specta]
pub async fn interview_guide_make(
    app: AppHandle,
    lic: State<'_, Arc<Service>>,
    db: State<'_, Db>,
    guides: State<'_, Arc<Guides>>,
    id: u32,
    fresh: bool,
) -> Result<(), String> {
    require_write(&lic).await?;
    make(&app, &db, &guides, i64::from(id), fresh).await?;
    // The news follows.
    guides.wake.notify_one();
    Ok(())
}

/// Keep your answer to a question in the guide as you type it. An empty answer removes it.
#[tauri::command]
#[specta::specta]
pub async fn interview_guide_answer(
    lic: State<'_, Arc<Service>>,
    db: State<'_, Db>,
    id: u32,
    question: String,
    answer: String,
) -> Result<(), String> {
    require_write(&lic).await?;
    practice::keep_answer(&db, i64::from(id), &question, &answer, None)
        .await
        .map_err(e)
}

/// Coaching feedback on your answer to a question in the guide, kept with the answer.
#[tauri::command]
#[specta::specta]
pub async fn interview_guide_feedback(
    app: AppHandle,
    lic: State<'_, Arc<Service>>,
    engine: State<'_, Arc<Engine>>,
    db: State<'_, Db>,
    id: u32,
    question: String,
    answer: String,
) -> Result<String, String> {
    require_write(&lic).await?;
    let id = i64::from(id);
    let posting = guide::posting_text(&db, id).await.map_err(e)?;
    let profile = ceevee_profile::repo::profile_text(&db).await.map_err(e)?;
    let worker = crate::ai_cmd::worker(&app, &engine).await?;
    let text = practice::feedback(&worker, &question, &answer, &profile, &posting)
        .await
        .map_err(e)?;
    // The person may have typed on while this ran, so only the feedback is new.
    let notes = practice::notes(&db, id).await.map_err(e)?;
    let latest = notes
        .iter()
        .rfind(|n| n.question == question.trim())
        .map_or(answer.as_str(), |n| n.answer.as_str());
    practice::keep_answer(&db, id, &question, latest, Some(&text))
        .await
        .map_err(e)?;
    Ok(text)
}

/// Someone on the list of people you will meet.
#[derive(Debug, Clone, Serialize, Type)]
pub struct Interviewer {
    pub id: u32,
    pub name: String,
    pub role: String,
}

/// Keep the list of people you will meet as you have it: add, correct or leave out anyone. CeeVee
/// then writes what to ask the new ones.
#[tauri::command]
#[specta::specta]
pub async fn interview_guide_people(
    lic: State<'_, Arc<Service>>,
    db: State<'_, Db>,
    guides: State<'_, Arc<Guides>>,
    id: u32,
    people: Vec<people::Entry>,
) -> Result<Vec<Interviewer>, String> {
    require_write(&lic).await?;
    let list = people::set(&db, i64::from(id), &people).await.map_err(e)?;
    guides.wake.notify_one();
    Ok(list
        .into_iter()
        .map(|p| Interviewer {
            id: p.id as u32,
            name: p.name,
            role: p.role,
        })
        .collect())
}

/// Set the company's website for the guide, when CeeVee found none or the wrong one. CeeVee then
/// writes about the company again. An empty address lets CeeVee look for it.
#[tauri::command]
#[specta::specta]
pub async fn interview_guide_site(
    lic: State<'_, Arc<Service>>,
    db: State<'_, Db>,
    guides: State<'_, Arc<Guides>>,
    id: u32,
    address: String,
) -> Result<(), String> {
    require_write(&lic).await?;
    guide::set_site(&db, i64::from(id), &address)
        .await
        .map_err(e)?;
    guides.wake.notify_one();
    Ok(())
}

/// Look for company news for the guide of a job CeeVee found in your email. For other jobs the
/// news comes by itself.
#[tauri::command]
#[specta::specta]
pub async fn interview_guide_news(
    app: AppHandle,
    lic: State<'_, Arc<Service>>,
    db: State<'_, Db>,
    guides: State<'_, Arc<Guides>>,
    id: u32,
) -> Result<(), String> {
    require_write(&lic).await?;
    look_up(&app, &db, &guides, i64::from(id), true).await
}

/// Whether interview guides come with company news.
#[tauri::command]
#[specta::specta]
pub async fn company_news(db: State<'_, Db>) -> Result<bool, String> {
    news::is_on(&db).await.map_err(e)
}

/// Turn company news in interview guides on or off.
#[tauri::command]
#[specta::specta]
pub async fn set_company_news(
    db: State<'_, Db>,
    guides: State<'_, Arc<Guides>>,
    on: bool,
) -> Result<(), String> {
    news::set_on(&db, on).await.map_err(e)?;
    guides.wake.notify_one();
    Ok(())
}

/// Open Google Calendar in your browser with the interview filled in. You save it there.
#[tauri::command]
#[specta::specta]
pub async fn interview_google_calendar(db: State<'_, Db>, id: u32) -> Result<(), String> {
    let g = guide::view(&db, i64::from(id)).await.map_err(e)?;
    if g.interview_at.is_empty() {
        return Err("No interview time is known for this application.".into());
    }
    let posting = match g.job {
        Some(job) => ceevee_search::postings::get(&db, i64::from(job)).await.ok(),
        None => None,
    };
    let link = ceevee_search::interview::google_calendar_link(
        &g.title,
        (!g.company.is_empty()).then_some(g.company.as_str()),
        &g.interview_at,
        posting.as_ref().map(|p| p.url.as_str()),
    )
    .ok_or("The interview time could not be read.")?;
    tauri_plugin_opener::open_url(&link, None::<&str>).map_err(e)
}

/// Save the one page for the day as a PDF in your Documents folder, under "CeeVee". Returns the
/// full path of the file.
#[tauri::command]
#[specta::specta]
pub async fn interview_day_pdf(
    app: AppHandle,
    db: State<'_, Db>,
    id: u32,
    a4: bool,
) -> Result<String, String> {
    let g = guide::view(&db, i64::from(id)).await.map_err(e)?;
    let title = format!("Interview day: {} {}", g.company, g.title);
    let sheet = guide::day::sheet(&g);
    let bytes = tauri::async_runtime::spawn_blocking(move || {
        ceevee_docs::day::pdf(&sheet, crate::commands::paper(a4))
    })
    .await
    .map_err(e)?
    .map_err(e)?;
    crate::commands::save_to_documents(&app, &title, "pdf", &bytes)
}
