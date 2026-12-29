//! The batch: sending several applications with one approval. The order and the rules are in
//! `ceevee_agent::batch`; this runs them one at a time in the background, and holds the commands the
//! screen calls.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ceevee_agent::batch::{self, End, Item, Limits, Next, State};
use ceevee_agent::batch_run::{check_one, refresh_documents, send_one, Problem};
use ceevee_agent::batch_view::{view, BatchView};
use ceevee_agent::notifications::Kind;
use ceevee_apply::chrome::{find_browser, ChromeDriver};
use ceevee_core::{Error, Result as Res};
use ceevee_db::Db;
use ceevee_search::sources::now_iso;
use ceevee_search::tracking;
use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, Manager, State as Shared};
use tokio::sync::Notify;

use crate::license_cmd::{require_write, Service};
use crate::notifications::notify;

/// How often to look again when there is nothing to do, such as for a new day.
const REST: Duration = Duration::from_secs(60);
/// The profile used to read forms out of sight. The person's own sign-ins are not in it.
const READING_PROFILE: &str = "browser-reading";
/// The profile the person signs in with, shared with "Start application".
const PROFILE: &str = "browser-profile";

/// The background work, shared with the commands.
#[derive(Default)]
pub struct Batch {
    wake: Notify,
    /// Windows left open because the person has something to finish in them, by batch item.
    open: Mutex<Vec<(i64, ChromeDriver)>>,
    /// Why approved ones wait, for the screen.
    waiting: Mutex<&'static str>,
}

impl Batch {
    fn keep_open(&self, id: i64, driver: ChromeDriver) {
        if let Ok(mut open) = self.open.lock() {
            open.push((id, driver));
        }
    }

    /// Close the window left open for `id`, if there is one.
    async fn close(&self, id: i64) {
        let taken = match self.open.lock() {
            Ok(mut open) => open
                .iter()
                .position(|(i, _)| *i == id)
                .map(|at| open.remove(at)),
            Err(_) => None,
        };
        if let Some((_, driver)) = taken {
            let _ = driver.close().await;
        }
    }
}

/// Start the background work.
pub fn spawn(app: AppHandle, db: Db) {
    let shared = Arc::new(Batch::default());
    app.manage(shared.clone());
    tauri::async_runtime::spawn(async move {
        if let Err(e) = batch::recover(&db).await {
            // Without this, one that was half sent could look ready, so nothing runs.
            tracing::error!("the batch could not start: {e}");
            return;
        }
        // Read since the person was last told.
        let mut ready = 0;
        loop {
            match step(&app, &db, &shared, &mut ready).await {
                Ok(true) => continue,
                Ok(false) => {}
                Err(e) => tracing::warn!("batch: {e}"),
            }
            tokio::select! {
                () = shared.wake.notified() => {}
                () = tokio::time::sleep(REST) => {}
            }
        }
    });
}

/// Do the next thing. `false` when there is nothing to do now. Approved ones go first, because the
/// person is done with those.
async fn step(app: &AppHandle, db: &Db, shared: &Batch, ready: &mut usize) -> Res<bool> {
    if let Some(lic) = app.try_state::<Arc<Service>>() {
        if require_write(&lic).await.is_err() {
            return Ok(false);
        }
    }
    let next = batch::next_to_send(db, &now_iso()).await?;
    if let Ok(mut waiting) = shared.waiting.lock() {
        *waiting = match &next {
            Next::DayFull => "day_full",
            Next::CompanyWait => "company_wait",
            Next::Send(_) | Next::Paused | Next::Nothing => "",
        };
    }
    if let Next::Send(item) = next {
        send(app, db, shared, &item).await?;
        return Ok(true);
    }
    if let Some(item) = batch::next_to_check(db).await? {
        return match check(app, db, &item).await? {
            Read::Ready => {
                *ready += 1;
                Ok(true)
            }
            Read::Stopped => Ok(true),
            // Whatever is wrong, such as no internet, needs a moment.
            Read::Later => Ok(false),
        };
    }
    if *ready > 0 {
        let title = match *ready {
            1 => "1 application is ready to check".to_string(),
            n => format!("{n} applications are ready to check"),
        };
        let body = "Open Jobs, then Batch, to read them. Nothing is sent until you approve it.";
        notify(app, db, Kind::ReadyForReview, &title, body).await;
        *ready = 0;
    }
    Ok(false)
}

fn data_dir(app: &AppHandle) -> Res<PathBuf> {
    app.path()
        .app_data_dir()
        .map_err(|e| Error::Other(e.to_string()))
}

fn documents_dir(app: &AppHandle, posting_id: i64) -> Res<PathBuf> {
    Ok(data_dir(app)?.join("apply").join(posting_id.to_string()))
}

async fn open_browser(app: &AppHandle, profile: &str, hidden: bool) -> Res<ChromeDriver> {
    let exe = find_browser().ok_or_else(|| {
        Error::Invalid("Install Google Chrome or Microsoft Edge to apply from CeeVee.".into())
    })?;
    ChromeDriver::launch(&exe, &data_dir(app)?.join(profile), hidden).await
}

/// How reading a form ended.
enum Read {
    Ready,
    Stopped,
    Later,
}

/// Write the documents for a job and read its form.
async fn check(app: &AppHandle, db: &Db, item: &Item) -> Res<Read> {
    let job = u32::try_from(item.posting_id).map_err(|e| Error::Other(e.to_string()))?;
    crate::add_job::write_documents(app, job).await;
    let mut read = check_in(app, db, item, READING_PROFILE, true).await;
    // A site that wants a sign-in, or hides its form from an unseen browser, may show it in the window
    // the person signed in with.
    if matches!(&read, Err(p) if p.no_form) {
        read = check_in(app, db, item, PROFILE, false).await;
    }
    match read {
        Ok(c) => {
            batch::checked(db, item.id, &c).await?;
            Ok(Read::Ready)
        }
        Err(p) => {
            batch::check_failed(db, item.id, &p.why, p.again).await?;
            Ok(if p.again { Read::Later } else { Read::Stopped })
        }
    }
}

async fn check_in(
    app: &AppHandle,
    db: &Db,
    item: &Item,
    profile: &str,
    hidden: bool,
) -> Result<batch::Checked, Problem> {
    let later = |e: Error| Problem {
        again: !matches!(e, Error::Invalid(_)),
        why: e.to_string(),
        no_form: false,
    };
    let dir = documents_dir(app, item.posting_id).map_err(later)?;
    let mut driver = open_browser(app, profile, hidden).await.map_err(later)?;
    let engine = app.state::<Arc<crate::models::Engine>>();
    let worker = crate::ai_cmd::worker(app, &engine).await.ok();
    let read = check_one(db, &mut driver, worker.as_ref(), item, &dir).await;
    let _ = driver.close().await;
    read
}

async fn send(app: &AppHandle, db: &Db, shared: &Batch, item: &Item) -> Res<()> {
    let opened = match documents_dir(app, item.posting_id) {
        Ok(dir) => open_browser(app, PROFILE, false).await.map(|d| (dir, d)),
        Err(e) => Err(e),
    };
    let (end, driver) = match opened {
        Ok((dir, mut driver)) => {
            let end = send_one(db, &mut driver, item, &dir).await;
            (end, Some(driver))
        }
        Err(e) => (End::Stopped(e.to_string()), None),
    };
    batch::finished(db, item.id, &end).await?;
    if let Some(driver) = driver {
        if end == End::Sent {
            let _ = driver.close().await;
        } else {
            shared.keep_open(item.id, driver);
        }
    }
    if end != End::Sent {
        let title = "An application needs you";
        let body = "Open Jobs, then Batch, to see why.";
        notify(app, db, Kind::ReadyForReview, title, body).await;
    }
    Ok(())
}

fn text(e: Error) -> String {
    e.to_string()
}

/// The batch: every job in it, what would be sent, and the person's limits.
#[tauri::command]
#[specta::specta]
pub async fn batch_view(
    db: Shared<'_, Db>,
    shared: Shared<'_, Arc<Batch>>,
) -> Result<BatchView, String> {
    let mut v = view(&db).await.map_err(text)?;
    if let Ok(waiting) = shared.waiting.lock() {
        v.waiting = (*waiting).into();
    }
    Ok(v)
}

/// What adding jobs to the batch did.
#[derive(Debug, Clone, Serialize, Type)]
pub struct BatchAdded {
    pub added: u32,
    /// The jobs left out, each as a sentence.
    pub left_out: Vec<String>,
}

/// Put jobs in the batch. CeeVee writes their documents and reads their forms; nothing is sent until
/// the person approves it.
#[tauri::command]
#[specta::specta]
pub async fn batch_add(
    lic: Shared<'_, Arc<Service>>,
    db: Shared<'_, Db>,
    shared: Shared<'_, Arc<Batch>>,
    jobs: Vec<u32>,
) -> Result<BatchAdded, String> {
    require_write(&lic).await?;
    let ids: Vec<i64> = jobs.into_iter().map(i64::from).collect();
    let mut left_out = Vec::new();
    let refused = batch::add(&db, &ids, &now_iso()).await.map_err(text)?;
    for r in &refused {
        let job = ceevee_search::postings::get(&db, r.posting_id)
            .await
            .map_err(text)?;
        left_out.push(format!("{}: {}.", job.title, r.why));
    }
    shared.wake.notify_one();
    Ok(BatchAdded {
        added: u32::try_from(ids.len() - refused.len()).unwrap_or_default(),
        left_out,
    })
}

/// Take a job out of the batch. One that was sent, or may have been, stays.
#[tauri::command]
#[specta::specta]
pub async fn batch_remove(
    db: Shared<'_, Db>,
    shared: Shared<'_, Arc<Batch>>,
    id: u32,
) -> Result<(), String> {
    batch::remove(&db, i64::from(id)).await.map_err(text)?;
    shared.close(i64::from(id)).await;
    Ok(())
}

/// The person's own answer to one question. Changing one takes back an approval.
#[tauri::command]
#[specta::specta]
pub async fn batch_answer(
    lic: Shared<'_, Arc<Service>>,
    db: Shared<'_, Db>,
    id: u32,
    question: u32,
    answer: String,
) -> Result<(), String> {
    require_write(&lic).await?;
    batch::set_answer(&db, i64::from(id), question as usize, &answer)
        .await
        .map(|_| ())
        .map_err(text)
}

/// Approve applications as they are shown. CeeVee sends them one at a time, within the limits.
#[tauri::command]
#[specta::specta]
pub async fn batch_approve(
    app: AppHandle,
    lic: Shared<'_, Arc<Service>>,
    db: Shared<'_, Db>,
    shared: Shared<'_, Arc<Batch>>,
    ids: Vec<u32>,
) -> Result<(), String> {
    require_write(&lic).await?;
    let ids: Vec<i64> = ids.into_iter().map(i64::from).collect();
    for id in &ids {
        let item = batch::get(&db, *id).await.map_err(text)?;
        if item.state == State::Review {
            let dir = documents_dir(&app, item.posting_id).map_err(text)?;
            refresh_documents(&db, &item, &dir).await.map_err(text)?;
        }
    }
    batch::approve(&db, &ids, &now_iso()).await.map_err(text)?;
    shared.wake.notify_one();
    Ok(())
}

/// Start one that stopped again from the beginning. It has to be approved again before it is sent.
#[tauri::command]
#[specta::specta]
pub async fn batch_retry(
    lic: Shared<'_, Arc<Service>>,
    db: Shared<'_, Db>,
    shared: Shared<'_, Arc<Batch>>,
    id: u32,
) -> Result<(), String> {
    require_write(&lic).await?;
    batch::retry(&db, i64::from(id), &now_iso())
        .await
        .map_err(text)?;
    shared.close(i64::from(id)).await;
    shared.wake.notify_one();
    Ok(())
}

/// The person says this one was sent: they finished it by hand, or the employer confirmed it.
#[tauri::command]
#[specta::specta]
pub async fn batch_mark_sent(
    lic: Shared<'_, Arc<Service>>,
    db: Shared<'_, Db>,
    shared: Shared<'_, Arc<Batch>>,
    id: u32,
) -> Result<(), String> {
    require_write(&lic).await?;
    let (id, now) = (i64::from(id), now_iso());
    let item = batch::get(&db, id).await.map_err(text)?;
    batch::mark_sent(&db, id, &now).await.map_err(text)?;
    let application = crate::commands::track_posting(&db, item.posting_id).await?;
    let status = tracking::get(&db, application).await.map_err(text)?.status;
    if status == tracking::Status::Draft {
        let (sent, by) = (tracking::Status::Sent, tracking::Cause::Manual);
        tracking::set_status(&db, application, sent, by, &now)
            .await
            .map_err(text)?;
    }
    shared.close(id).await;
    Ok(())
}

/// How many applications may go out in a day, and how long to wait before the same company again.
#[tauri::command]
#[specta::specta]
pub async fn batch_set_limits(
    lic: Shared<'_, Arc<Service>>,
    db: Shared<'_, Db>,
    shared: Shared<'_, Arc<Batch>>,
    per_day: u32,
    company_days: u32,
) -> Result<(), String> {
    require_write(&lic).await?;
    let limits = Limits {
        per_day: per_day.into(),
        company_days: company_days.into(),
    };
    batch::set_limits(&db, limits).await.map_err(text)?;
    shared.wake.notify_one();
    Ok(())
}

/// Pause or resume sending. The one being sent finishes; forms are still read.
#[tauri::command]
#[specta::specta]
pub async fn batch_set_paused(
    db: Shared<'_, Db>,
    shared: Shared<'_, Arc<Batch>>,
    paused: bool,
) -> Result<(), String> {
    batch::set_paused(&db, paused).await.map_err(text)?;
    shared.wake.notify_one();
    Ok(())
}
