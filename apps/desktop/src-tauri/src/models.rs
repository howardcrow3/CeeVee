//! The local model: what the machine can run, and a download you can watch and cancel.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use ceevee_ai::catalog::{Catalog, Role};
use serde::Serialize;
use specta::Type;
use tauri::Manager;

/// Shared between the download task and the commands that ask how it is going.
#[derive(Default)]
pub struct DownloadState {
    downloaded: AtomicU64,
    total: AtomicU64,
    running: AtomicBool,
    cancel: AtomicBool,
    error: Mutex<String>,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct ModelStatus {
    pub ram_gb: u32,
    pub id: String,
    pub name: String,
    pub size_mb: u32,
    pub installed: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct DownloadProgress {
    pub running: bool,
    pub downloaded_mb: u32,
    pub total_mb: u32,
    pub error: String,
}

/// This app's name in the shared model folder's `.users` registry.
const APP_ID: &str = "ceevee";

/// The model folder shared by every Turtlebox app (`studio.turtlebox/models` under the platform
/// data directory). Models CeeVee kept in its own folder are moved there the first time.
fn models_dir(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let shared =
        ceevee_ai::shared::shared_models_dir(&app.path().data_dir().map_err(|e| e.to_string())?);
    let old = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?
        .join("models");
    if let Err(e) = ceevee_ai::shared::migrate_from(&old, &shared) {
        tracing::warn!("could not move models to the shared folder: {e}");
    }
    Ok(shared)
}

fn mb(bytes: u64) -> u32 {
    (bytes / 1_000_000) as u32
}

/// The model suited to this machine, and whether it is already on disk.
#[tauri::command]
#[specta::specta]
pub async fn model_status(app: tauri::AppHandle) -> Result<ModelStatus, String> {
    let ram = ceevee_ai::hardware::total_ram_gb();
    let catalog = Catalog::builtin();
    let entry = catalog
        .recommend(Role::General, ram)
        .ok_or("This computer does not have enough memory for the built-in models.")?;
    let dir = models_dir(&app)?;
    let installed = dir.join(&entry.file).exists();
    if installed {
        let _ = ceevee_ai::shared::register_use(&dir, APP_ID, std::slice::from_ref(&entry.file));
    }
    Ok(ModelStatus {
        ram_gb: ram as u32,
        id: entry.id.clone(),
        name: entry.name.clone(),
        size_mb: mb(entry.size_bytes),
        installed,
    })
}

/// Start downloading the model in the background. Progress comes from `model_progress`.
#[tauri::command]
#[specta::specta]
pub async fn start_model_download(
    app: tauri::AppHandle,
    state: tauri::State<'_, Arc<DownloadState>>,
    id: String,
) -> Result<(), String> {
    let entry = Catalog::builtin()
        .get(&id)
        .cloned()
        .ok_or("Unknown model.")?;
    if state.running.swap(true, Ordering::SeqCst) {
        return Err("A download is already running.".into());
    }
    state.cancel.store(false, Ordering::SeqCst);
    state.downloaded.store(0, Ordering::SeqCst);
    state.total.store(entry.size_bytes, Ordering::SeqCst);
    if let Ok(mut e) = state.error.lock() {
        e.clear();
    }
    let dir = models_dir(&app)?;
    let st = Arc::clone(&state);
    tauri::async_runtime::spawn(async move {
        let result = ceevee_ai::download::download(&entry, &dir, &st.cancel, |p| {
            st.downloaded.store(p.downloaded, Ordering::Relaxed);
            st.total.store(p.total, Ordering::Relaxed);
        })
        .await;
        if result.is_ok() {
            let _ =
                ceevee_ai::shared::register_use(&dir, APP_ID, std::slice::from_ref(&entry.file));
        }
        if let Err(e) = result {
            if !st.cancel.load(Ordering::SeqCst) {
                if let Ok(mut m) = st.error.lock() {
                    *m = e.to_string();
                }
            }
        }
        st.running.store(false, Ordering::SeqCst);
    });
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub fn model_progress(state: tauri::State<'_, Arc<DownloadState>>) -> DownloadProgress {
    DownloadProgress {
        running: state.running.load(Ordering::SeqCst),
        downloaded_mb: mb(state.downloaded.load(Ordering::Relaxed)),
        total_mb: mb(state.total.load(Ordering::Relaxed)),
        error: state.error.lock().map(|e| e.clone()).unwrap_or_default(),
    }
}

/// Stop the download. What was fetched is kept, so starting again resumes.
#[tauri::command]
#[specta::specta]
pub fn cancel_model_download(state: tauri::State<'_, Arc<DownloadState>>) {
    state.cancel.store(true, Ordering::SeqCst);
}

/// The running engine, started the first time the AI is asked for something.
#[derive(Default)]
pub struct Engine {
    worker: Mutex<Option<ceevee_ai::ModelWorker>>,
}

#[cfg(feature = "llama")]
fn local_backend(path: &std::path::Path) -> ceevee_core::Result<Box<dyn ceevee_ai::LlmBackend>> {
    if !path.exists() {
        return Err(ceevee_core::Error::Other(
            "Download the model in Settings first.".into(),
        ));
    }
    Ok(Box::new(ceevee_ai::llama::LlamaCppBackend::new(path)))
}

#[cfg(not(feature = "llama"))]
fn local_backend(_path: &std::path::Path) -> ceevee_core::Result<Box<dyn ceevee_ai::LlmBackend>> {
    Err(ceevee_core::Error::Other(
        "This build of CeeVee does not include the local AI engine.".into(),
    ))
}

/// One worker for everything: Turtle AI cloud for the features sent there, the local model for
/// the rest and whenever the cloud can't answer. The local model is only loaded when needed.
fn start_worker(
    cloud: Arc<ceevee_ai::cloud::CloudClient>,
    path: PathBuf,
) -> ceevee_ai::ModelWorker {
    let backend =
        ceevee_ai::cloud::RoutedBackend::new(cloud, Box::new(move || local_backend(&path)));
    ceevee_ai::ModelWorker::spawn(backend, std::time::Duration::from_secs(300))
}

/// What the chat shows while an answer is being written: the visible text so far, never the
/// model's reasoning.
#[derive(Clone, serde::Serialize)]
struct ChatToken {
    id: String,
    text: String,
}

/// Ask the AI one question. The answer is sent piece by piece as `chat-token` events tagged with
/// `request_id`, and the whole cleaned answer is returned at the end. The model's reasoning
/// (`<think>` blocks) is never shown.
#[tauri::command]
#[specta::specta]
pub async fn ask_model(
    app: tauri::AppHandle,
    engine: tauri::State<'_, Arc<Engine>>,
    prompt: String,
    request_id: Option<String>,
) -> Result<String, String> {
    use tauri::Emitter;
    let worker = crate::ai_cmd::worker(&app, &engine).await?;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<String>();
    // Qwen3 reads /no_think as "answer directly"; other models ignore it.
    let job = worker.submit(
        ceevee_ai::Priority::Interactive,
        ceevee_ai::GenerateRequest::new(format!("{prompt} /no_think")),
        Some(tx),
    );
    let pump_app = app.clone();
    let pump = tokio::spawn(async move {
        let mut filter = ceevee_ai::think::ThinkFilter::default();
        while let Some(piece) = rx.recv().await {
            let text = filter.push(&piece);
            if let (false, Some(id)) = (text.is_empty(), &request_id) {
                let _ = pump_app.emit(
                    "chat-token",
                    ChatToken {
                        id: id.clone(),
                        text,
                    },
                );
            }
        }
    });
    let result = job
        .result
        .await
        .map_err(|_| "The model stopped before it answered.".to_string())?
        .map_err(|e| e.to_string());
    let _ = pump.await;
    result.map(|t| ceevee_ai::think::strip_think(&t))
}

/// The model worker, starting the engine if needed. Async commands use `ai_cmd::worker`, which
/// brings the AI settings up to date first.
pub fn worker_for(
    app: &tauri::AppHandle,
    engine: &Engine,
) -> Result<ceevee_ai::ModelWorker, String> {
    let ram = ceevee_ai::hardware::total_ram_gb();
    let catalog = Catalog::builtin();
    let entry = catalog
        .recommend(Role::General, ram)
        .ok_or("This computer does not have enough memory for the built-in models.")?;
    let path = models_dir(app)?.join(&entry.file);
    let cloud = app
        .try_state::<Arc<ceevee_ai::cloud::CloudClient>>()
        .ok_or("The AI is still starting. Try again in a moment.")?
        .inner()
        .clone();
    // On this computer only, a missing model is the answer right away. With the cloud chosen the
    // worker starts anyway and only needs the model if the cloud can't answer.
    if cloud.config().settings.engine == ceevee_ai::cloud::Engine::Local && !path.exists() {
        return Err("Download the model in Settings first.".into());
    }
    let mut slot = engine.worker.lock().map_err(|e| e.to_string())?;
    if slot.is_none() {
        *slot = Some(start_worker(cloud, path));
    }
    slot.clone()
        .ok_or_else(|| "The model did not start.".into())
}

/// Run one prompt, starting the engine if needed. `task` decides which Turtle AI cloud switch
/// applies; `None` counts as chat.
pub async fn generate(
    app: &tauri::AppHandle,
    engine: &Engine,
    prompt: String,
    task: Option<&str>,
) -> Result<String, String> {
    let worker = crate::ai_cmd::worker(app, engine).await?;
    let mut req = ceevee_ai::GenerateRequest::new(prompt);
    req.task = task.map(str::to_string);
    let job = worker.submit(ceevee_ai::Priority::Interactive, req, None);
    job.result
        .await
        .map_err(|_| "The model stopped before it answered.".to_string())?
        .map_err(|e| e.to_string())
}
