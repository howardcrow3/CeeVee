//! The browser extension's side of the app: starts the local bridge and lets the person approve
//! or remove browsers. What the extension may do is decided in `ceevee-bridge`.

use std::sync::{Arc, Mutex};

use ceevee_bridge::protocol::CaptureReply;
use ceevee_bridge::{Backend, Bridge, Prepared};
use ceevee_db::Db;
use ceevee_docs::render::Paper;
use serde::Serialize;
use specta::Type;
use tauri::{Emitter, Manager};

use crate::license_cmd::{self, Service};

const TOKENS: &str = "extension.tokens";

/// Sent to the UI with the ids of the jobs the person wants to see, to open Jobs on them.
const SHOW_JOBS: &str = "show-jobs";

/// The running bridge, once it has started.
#[derive(Default)]
pub struct ExtensionState(Mutex<Option<Arc<Bridge>>>);

impl ExtensionState {
    fn bridge(&self) -> Option<Arc<Bridge>> {
        self.0.lock().ok().and_then(|g| g.clone())
    }
}

/// Start the bridge in the background. A failure to start is logged; the app works without it.
pub fn setup(app: &tauri::App, db: Db) {
    app.manage(ExtensionState::default());
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        let dir = match crate::paths::folder(&handle, crate::paths::Folder::Data) {
            Ok(d) => d.join("apply").join("extension"),
            Err(e) => {
                tracing::warn!("extension bridge not started: {e}");
                return;
            }
        };
        let tokens: Vec<String> = db
            .get_setting(TOKENS)
            .await
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let (answers_db, doc_db, save_db, capture_db) =
            (db.clone(), db.clone(), db.clone(), db.clone());
        let (answers_handle, doc_handle, capture_handle) =
            (handle.clone(), handle.clone(), handle.clone());
        let (doc_dir, answers_dir) = (dir.clone(), dir);
        let backend = Backend {
            answers: Box::new(move |url| {
                let (db, handle, dir) = (
                    answers_db.clone(),
                    answers_handle.clone(),
                    answers_dir.clone(),
                );
                Box::pin(async move {
                    // A job that cannot be looked up is still filled in, with the base resume.
                    let job = ceevee_agent::apply_prep::posting_for_page(&db, &url)
                        .await
                        .unwrap_or_else(|e| {
                            tracing::warn!("could not look up the job for this page: {e}");
                            None
                        });
                    prepared(&db, &handle, &dir, job).await
                })
            }),
            document: Box::new(move |which, job| {
                let (db, handle, dir) = (doc_db.clone(), doc_handle.clone(), doc_dir.clone());
                Box::pin(async move {
                    let a = prepared(&db, &handle, &dir, job).await?.answers;
                    let path = match which.as_str() {
                        "resume" => a.resume_pdf,
                        "cover_letter" => a.cover_letter_pdf,
                        _ => None,
                    };
                    let Some(path) = path else {
                        return Ok(None);
                    };
                    let bytes = std::fs::read(&path).map_err(|e| e.to_string())?;
                    let name = std::path::Path::new(&path)
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_else(|| format!("{which}.pdf"));
                    Ok(Some((name, bytes)))
                })
            }),
            capture: Box::new(move |sent| {
                let (db, handle) = (capture_db.clone(), capture_handle.clone());
                Box::pin(async move {
                    let jobs: Vec<_> = sent
                        .jobs
                        .into_iter()
                        .map(|j| ceevee_search::captured::BrowserJob {
                            title: j.title,
                            company: j.company,
                            location: j.location,
                            url: j.url,
                        })
                        .collect();
                    let postings = ceevee_search::captured::from_browser(&jobs);
                    let s = ceevee_search::captured::store(
                        &db,
                        &postings,
                        &ceevee_search::sources::now_iso(),
                    )
                    .await
                    .map_err(|e| e.to_string())?;
                    if sent.show {
                        crate::show_main_window(&handle);
                        let _ = handle.emit(SHOW_JOBS, &s.ids);
                    }
                    Ok(CaptureReply {
                        new: s.new,
                        duplicates: s.duplicates,
                        blocked: s.blocked,
                        shown: sent.show,
                    })
                })
            }),
            tokens_changed: Box::new(move |list| {
                let db = save_db.clone();
                tauri::async_runtime::spawn(async move {
                    let json = serde_json::to_string(&list).unwrap_or_else(|_| "[]".into());
                    if let Err(e) = db.set_setting(TOKENS, &json).await {
                        tracing::warn!("could not save the connected browsers: {e}");
                    }
                });
            }),
        };
        match Bridge::start(backend, tokens).await {
            Ok(b) => {
                if let Some(state) = handle.try_state::<ExtensionState>() {
                    if let Ok(mut g) = state.0.lock() {
                        *g = Some(Arc::new(b));
                    }
                }
            }
            Err(e) => tracing::warn!("extension bridge not started: {e}"),
        }
    });
}

/// The person's answers, only while the trial or a license allows working. For a saved job they come
/// with the resume and cover letter made for it.
async fn prepared(
    db: &Db,
    handle: &tauri::AppHandle,
    dir: &std::path::Path,
    job: Option<i64>,
) -> Result<Prepared, String> {
    if let Some(svc) = handle.try_state::<Arc<Service>>() {
        license_cmd::require_write(&svc).await?;
    }
    if let Some(id) = job {
        let dir = dir.join(id.to_string());
        let i = ceevee_agent::apply_prep::gather(db, id, &dir, Paper::UsLetter)
            .await
            .map_err(|e| e.to_string())?;
        return Ok(Prepared {
            note: ceevee_apply::submit::unsupported_note(&i.unsupported),
            answers: i.answers,
            job,
        });
    }
    let answers = ceevee_agent::apply_prep::gather_general(db, dir, Paper::UsLetter)
        .await
        .map_err(|e| e.to_string())?;
    Ok(Prepared {
        answers,
        ..Prepared::default()
    })
}

/// What the Browser tab shows.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ExtensionView {
    /// True once the local connection is up.
    pub running: bool,
    /// How many browsers are connected.
    pub connected: u32,
    /// A browser asking to connect, waiting for approval: its id and name. Empty when none.
    pub pending_id: String,
    pub pending_browser: String,
    /// Seconds since a connected browser last checked in. `None` if none has since CeeVee started.
    pub last_seen_secs: Option<u32>,
    /// The extension's Chrome Web Store page, where it is installed from.
    pub store_url: String,
}

/// The extension's Chrome Web Store page. Chrome, Edge and Brave can all install from it.
pub const STORE_URL: &str =
    "https://chromewebstore.google.com/detail/ceevee/oahlgpbliolhollaehddaiiheipdafon";

#[tauri::command]
#[specta::specta]
pub fn extension_status(state: tauri::State<'_, ExtensionState>) -> ExtensionView {
    match state.bridge() {
        None => ExtensionView {
            running: false,
            connected: 0,
            pending_id: String::new(),
            pending_browser: String::new(),
            last_seen_secs: None,
            store_url: STORE_URL.into(),
        },
        Some(b) => {
            let p = b.pending();
            ExtensionView {
                running: true,
                connected: u32::try_from(b.connected()).unwrap_or(u32::MAX),
                pending_id: p.as_ref().map(|p| p.id.clone()).unwrap_or_default(),
                pending_browser: p.map(|p| p.browser).unwrap_or_default(),
                last_seen_secs: b
                    .last_seen_secs()
                    .map(|s| u32::try_from(s).unwrap_or(u32::MAX)),
                store_url: STORE_URL.into(),
            }
        }
    }
}

/// Let the browser that is asking connect.
#[tauri::command]
#[specta::specta]
pub fn extension_approve(
    state: tauri::State<'_, ExtensionState>,
    id: String,
) -> Result<(), String> {
    let b = state.bridge().ok_or("The connection is not running.")?;
    if b.approve(&id) {
        Ok(())
    } else {
        Err("That request has expired. Ask again from the browser.".into())
    }
}

/// Turn the browser that is asking away.
#[tauri::command]
#[specta::specta]
pub fn extension_deny(state: tauri::State<'_, ExtensionState>, id: String) {
    if let Some(b) = state.bridge() {
        b.deny(&id);
    }
}

/// Disconnect every browser; each must be approved again.
#[tauri::command]
#[specta::specta]
pub fn extension_disconnect_all(state: tauri::State<'_, ExtensionState>) {
    if let Some(b) = state.bridge() {
        b.disconnect_all();
    }
}

/// Open the extension's Chrome Web Store page. Only the fixed address can be opened.
#[tauri::command]
#[specta::specta]
pub fn extension_open_store() -> Result<(), String> {
    tauri_plugin_opener::open_url(STORE_URL, None::<&str>).map_err(|e| e.to_string())
}
