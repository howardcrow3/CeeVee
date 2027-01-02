//! Import jobs from a spreadsheet exported by a job site. The person opens a file (on the Jobs
//! page or by dropping it in chat); CeeVee reads it, finds the columns, checks every link is still
//! alive in the background, and adds the jobs the person keeps. The companies in the file are
//! offered as companies to watch. The chat and an approved request from an outside AI app use the
//! same steps.

use std::sync::atomic::Ordering;
use std::sync::Arc;

use ceevee_agent::tools::{FnTool, Registry, Risk, ToolSpec};
use ceevee_ai::task::{self, Prepared};
use ceevee_ai::worker::Priority;
use ceevee_core::Error;
use ceevee_db::Db;
use ceevee_search::resolve;
use ceevee_search::sheet_import::{self as sheet, LinkState, Mapping, Progress, Session};
use ceevee_search::sources::{now_iso, HttpFetcher};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use specta::Type;
use tauri::async_runtime::Mutex;
use tauri::Manager;

use crate::models::Engine;

type Res<T> = Result<T, String>;

/// The file being reviewed. One at a time; opening another replaces it.
#[derive(Default)]
pub struct SheetState {
    session: Mutex<Option<Session>>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct SheetColumns {
    pub header: u32,
    pub company: Option<u32>,
    pub title: Option<u32>,
    pub location: Option<u32>,
    pub url: Option<u32>,
    pub description: Option<u32>,
    pub about_company: Option<u32>,
    pub pay: Option<u32>,
}

impl SheetColumns {
    fn of(m: &Mapping) -> Self {
        let n = |v: Option<usize>| v.and_then(|v| u32::try_from(v).ok());
        Self {
            header: u32::try_from(m.header).unwrap_or(0),
            company: n(m.company),
            title: n(m.title),
            location: n(m.location),
            url: n(m.url),
            description: n(m.description),
            about_company: n(m.about_company),
            pay: n(m.pay),
        }
    }
    fn mapping(&self) -> Mapping {
        let n = |v: Option<u32>| v.map(|v| v as usize);
        Mapping {
            header: self.header as usize,
            company: n(self.company),
            title: n(self.title),
            location: n(self.location),
            url: n(self.url),
            description: n(self.description),
            about_company: n(self.about_company),
            pay: n(self.pay),
        }
    }
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct SheetJob {
    pub index: u32,
    /// The row in the file, counting from 1.
    pub row: u32,
    pub company: String,
    pub title: String,
    pub location: String,
    pub url: String,
    /// CeeVee already has this job.
    pub known: bool,
    /// `waiting` before the check, then `live`, `moved`, `repaired`, `expired`, `unchecked` or `no_link`.
    pub status: String,
    /// A sentence about the status, or the new link for a repaired one.
    pub note: String,
    /// The link that would be saved.
    pub keep_url: String,
    /// Whether it is ticked to be added.
    pub selected: bool,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct SheetView {
    pub name: String,
    pub headers: Vec<String>,
    pub columns: SheetColumns,
    /// Company and job title were both found.
    pub columns_ok: bool,
    pub skipped: u32,
    pub repeated: u32,
    pub jobs: Vec<SheetJob>,
    pub checked: bool,
    pub running: bool,
    pub done: u32,
    pub total: u32,
    /// One plain sentence about where things stand.
    pub summary: String,
}

fn status_of(s: &Option<LinkState>, orig: &str) -> (String, String, String) {
    match s {
        None => ("waiting".into(), String::new(), String::new()),
        Some(LinkState::Live) => ("live".into(), "Still posted.".into(), orig.into()),
        Some(LinkState::Moved { url }) => {
            ("moved".into(), "The link has moved.".into(), url.clone())
        }
        Some(LinkState::Replaced { url, title }) => (
            "repaired".into(),
            format!("The old link is dead. Found \"{title}\" on the company's job board."),
            url.clone(),
        ),
        Some(LinkState::Expired { reason }) => ("expired".into(), reason.clone(), String::new()),
        Some(LinkState::Unchecked { reason }) => ("unchecked".into(), reason.clone(), orig.into()),
        Some(LinkState::NoLink) => (
            "no_link".into(),
            "This row has no link.".into(),
            String::new(),
        ),
    }
}

fn plural(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

fn summary(s: &Session) -> String {
    let c = s.counts();
    if !s.is_checked() {
        return format!(
            "{} in this file. Checking the links takes a minute.",
            plural(c.total, "job", "jobs")
        );
    }
    let mut parts = vec![format!("{} still posted", c.live)];
    if c.repaired > 0 {
        parts.push(format!("{} found again on the company's board", c.repaired));
    }
    if c.expired > 0 {
        parts.push(format!("{} closed or gone", c.expired));
    }
    if c.unchecked > 0 {
        parts.push(format!("{} that could not be checked", c.unchecked));
    }
    if c.no_link > 0 {
        parts.push(format!("{} with no link", c.no_link));
    }
    let known = if c.known > 0 {
        format!(" {} already in CeeVee.", c.known)
    } else {
        String::new()
    };
    format!(
        "{}: {}.{known}",
        plural(c.total, "job", "jobs"),
        parts.join(", ")
    )
}

fn view_of(s: &Session) -> SheetView {
    let v = s.view();
    let p = &s.progress;
    let jobs = v
        .jobs
        .iter()
        .map(|j| {
            let (status, note, keep_url) = status_of(&j.state, j.url.as_deref().unwrap_or(""));
            SheetJob {
                index: j.index as u32,
                row: j.row as u32,
                company: j.company.clone(),
                title: j.title.clone(),
                location: j.location.clone().unwrap_or_default(),
                url: j.url.clone().unwrap_or_default(),
                known: j.known,
                status,
                note,
                keep_url,
                selected: j.selected,
            }
        })
        .collect();
    SheetView {
        name: v.name,
        headers: v.headers,
        columns: SheetColumns::of(&v.mapping),
        columns_ok: v.mapping.complete(),
        skipped: v.skipped as u32,
        repeated: v.repeated as u32,
        jobs,
        checked: v.checked,
        running: p.running.load(Ordering::Relaxed),
        done: p.done.load(Ordering::Relaxed) as u32,
        total: p.total.load(Ordering::Relaxed) as u32,
        summary: summary(s),
    }
}

/// Ask the local model which column is which, for a file whose headers do not say.
async fn ask_ai(app: &tauri::AppHandle, s: &Session) -> Option<Mapping> {
    let engine = app.state::<Arc<Engine>>();
    let worker = crate::ai_cmd::worker(app, &engine).await.ok()?;
    let col = json!({ "type": ["integer", "null"], "minimum": 0 });
    let schema = json!({
        "type": "object",
        "required": ["company", "title", "location", "url", "description", "about_company", "pay"],
        "properties": {
            "company": col, "title": col, "location": col, "url": col,
            "description": col, "about_company": col, "pay": col
        }
    });
    let grammar = ceevee_ai::grammar::json_schema_to_gbnf(&schema).ok()?;
    let prompt = sheet::ai_prompt(s.table());
    let out = task::run_prompt::<Value>(
        &worker,
        &Prepared {
            id: "sheet_columns",
            version: 1,
            schema: &schema,
            grammar: &grammar,
            prompt: &prompt,
            max_tokens: 150,
            temperature: 0.0,
        },
        Priority::Interactive,
    )
    .await
    .ok()?;
    sheet::from_ai(&out.value.to_string(), s.table())
}

async fn open_session(app: &tauri::AppHandle, name: &str, bytes: &[u8]) -> Res<SheetView> {
    let mut s = Session::open(name, bytes).map_err(|e| e.to_string())?;
    if !s.mapping().complete() {
        if let Some(m) = ask_ai(app, &s).await {
            s.set_mapping(m);
        }
    }
    let db = app.state::<Db>();
    s.refresh_known(&db).await.map_err(|e| e.to_string())?;
    let v = view_of(&s);
    let st = app.state::<Arc<SheetState>>();
    *st.session.lock().await = Some(s);
    Ok(v)
}

/// Read a spreadsheet or CSV of job listings. Nothing is saved yet.
#[tauri::command]
#[specta::specta]
pub async fn sheet_open(app: tauri::AppHandle, name: String, bytes: Vec<u8>) -> Res<SheetView> {
    open_session(&app, &name, &bytes).await
}

/// The file being reviewed, or `None` when there is none.
#[tauri::command]
#[specta::specta]
pub async fn sheet_view(state: tauri::State<'_, Arc<SheetState>>) -> Res<Option<SheetView>> {
    Ok(state.session.lock().await.as_ref().map(view_of))
}

/// Use other columns when CeeVee guessed wrong.
#[tauri::command]
#[specta::specta]
pub async fn sheet_set_columns(
    state: tauri::State<'_, Arc<SheetState>>,
    db: tauri::State<'_, Db>,
    columns: SheetColumns,
) -> Res<SheetView> {
    let mut g = state.session.lock().await;
    let s = g.as_mut().ok_or("There is no file open.")?;
    s.set_mapping(columns.mapping());
    s.refresh_known(&db).await.map_err(|e| e.to_string())?;
    Ok(view_of(s))
}

/// Start checking every link in the background. Poll `sheet_view` for progress.
pub async fn start_check(app: &tauri::AppHandle) -> Res<()> {
    let state = app.state::<Arc<SheetState>>();
    let (cands, progress): (_, Arc<Progress>) = {
        let g = state.session.lock().await;
        let s = g.as_ref().ok_or("There is no file open.")?;
        if s.progress.running.load(Ordering::Relaxed) {
            return Ok(());
        }
        s.progress.running.store(true, Ordering::Relaxed);
        s.progress
            .total
            .store(s.candidates().len(), Ordering::Relaxed);
        s.progress.done.store(0, Ordering::Relaxed);
        (s.candidates().to_vec(), s.progress.clone())
    };
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let db = app.state::<Db>();
        let Ok(fetcher) = HttpFetcher::new() else {
            progress.running.store(false, Ordering::Relaxed);
            return;
        };
        let out = Session::check(&cands, &progress, &db, &fetcher).await;
        let state = app.state::<Arc<SheetState>>();
        let mut g = state.session.lock().await;
        if let Some(s) = g.as_mut().filter(|s| Arc::ptr_eq(&s.progress, &progress)) {
            s.set_checked(out);
        }
    });
    Ok(())
}

#[tauri::command]
#[specta::specta]
pub async fn sheet_check(app: tauri::AppHandle) -> Res<()> {
    start_check(&app).await
}

/// Stop checking. What was checked so far is kept.
#[tauri::command]
#[specta::specta]
pub async fn sheet_cancel(state: tauri::State<'_, Arc<SheetState>>) -> Res<()> {
    if let Some(s) = state.session.lock().await.as_ref() {
        s.progress.cancel.store(true, Ordering::Relaxed);
    }
    Ok(())
}

/// Forget the open file.
#[tauri::command]
#[specta::specta]
pub async fn sheet_close(state: tauri::State<'_, Arc<SheetState>>) -> Res<()> {
    if let Some(s) = state.session.lock().await.take() {
        s.progress.cancel.store(true, Ordering::Relaxed);
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct SheetAdded {
    pub added: u32,
    pub existing: u32,
    pub blocked: u32,
    pub no_link: u32,
    pub message: String,
}

fn added_message(s: &sheet::Summary) -> String {
    let mut m = format!("Added {}.", plural(s.added, "job", "jobs"));
    if s.existing > 0 {
        m += &format!(" {} already in CeeVee.", s.existing);
    }
    if s.blocked > 0 {
        m += &format!(" {} skipped from blocked companies.", s.blocked);
    }
    if s.no_link > 0 {
        m += &format!(" {} skipped for having no link.", s.no_link);
    }
    m
}

async fn add_chosen(app: &tauri::AppHandle, chosen: Option<Vec<usize>>) -> Res<SheetAdded> {
    let db = app.state::<Db>();
    let st = app.state::<Arc<SheetState>>();
    let g = st.session.lock().await;
    let s = g.as_ref().ok_or("There is no file open.")?;
    let chosen = chosen.unwrap_or_else(|| {
        s.view()
            .jobs
            .iter()
            .filter(|j| j.selected)
            .map(|j| j.index)
            .collect()
    });
    let r = s
        .add(&db, &chosen, &now_iso())
        .await
        .map_err(|e| e.to_string())?;
    Ok(SheetAdded {
        added: r.added as u32,
        existing: r.existing as u32,
        blocked: r.blocked as u32,
        no_link: r.no_link as u32,
        message: added_message(&r),
    })
}

/// Add the chosen jobs (their positions in the list) as saved jobs.
#[tauri::command]
#[specta::specta]
pub async fn sheet_add(
    app: tauri::AppHandle,
    lic: tauri::State<'_, Arc<crate::license_cmd::Service>>,
    chosen: Vec<u32>,
) -> Res<SheetAdded> {
    crate::license_cmd::require_write(&lic).await?;
    add_chosen(&app, Some(chosen.into_iter().map(|i| i as usize).collect())).await
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct SheetCompany {
    pub name: String,
    pub jobs: u32,
    pub about: String,
    pub watched: bool,
}

/// The companies in the file, most jobs first.
#[tauri::command]
#[specta::specta]
pub async fn sheet_companies(
    state: tauri::State<'_, Arc<SheetState>>,
    db: tauri::State<'_, Db>,
) -> Res<Vec<SheetCompany>> {
    let g = state.session.lock().await;
    let s = g.as_ref().ok_or("There is no file open.")?;
    Ok(s.companies(&db)
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|c| SheetCompany {
            name: c.name,
            jobs: c.jobs as u32,
            about: c.about.unwrap_or_default(),
            watched: c.watched,
        })
        .collect())
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct SheetWatched {
    pub name: String,
    /// The job board found for it, or empty.
    pub board: String,
    pub note: String,
}

async fn watch_named(app: &tauri::AppHandle, names: Vec<String>) -> Res<Vec<SheetWatched>> {
    let db = app.state::<Db>();
    let offers = {
        let st = app.state::<Arc<SheetState>>();
        let g = st.session.lock().await;
        let s = g.as_ref().ok_or("There is no file open.")?;
        s.companies(&db).await.map_err(|e| e.to_string())?
    };
    let fetcher = HttpFetcher::new().map_err(|e| e.to_string())?;
    let mut out = Vec::new();
    for name in names {
        let link = offers
            .iter()
            .find(|o| o.name == name)
            .and_then(|o| o.sample_link.clone());
        match resolve::add_watched(&db, &fetcher, &name, link.as_deref()).await {
            Ok(a) => out.push(SheetWatched {
                name: a.company.name,
                board: a
                    .board
                    .map(|b| b.kind.as_str().to_string())
                    .unwrap_or_default(),
                note: a.note.unwrap_or_default(),
            }),
            Err(e) => out.push(SheetWatched {
                name,
                board: String::new(),
                note: e.to_string(),
            }),
        }
    }
    Ok(out)
}

/// Watch these companies (by the names `sheet_companies` gave) and find their job boards.
#[tauri::command]
#[specta::specta]
pub async fn sheet_watch(
    app: tauri::AppHandle,
    lic: tauri::State<'_, Arc<crate::license_cmd::Service>>,
    names: Vec<String>,
) -> Res<Vec<SheetWatched>> {
    crate::license_cmd::require_write(&lic).await?;
    watch_named(&app, names).await
}

/// Carry out an approved request from an outside AI app: read the CSV it sent, check the links
/// and save the jobs that are still posted.
pub async fn import_text(app: &tauri::AppHandle, csv: &str) -> Res<String> {
    open_session(app, "From an AI app", csv.as_bytes()).await?;
    start_check(app).await?;
    // Wait for the check: an approved import is one action, and the person is not watching it.
    loop {
        tokio::time::sleep(std::time::Duration::from_millis(500)).await;
        let st = app.state::<Arc<SheetState>>();
        let g = st.session.lock().await;
        match g.as_ref() {
            Some(s) if s.is_checked() => break,
            Some(_) => {}
            None => return Err("The import was closed.".into()),
        }
    }
    let r = add_chosen(app, None).await?;
    Ok(r.message)
}

// ---- Chat tools ----------------------------------------------------------------------------

fn tool_err(e: String) -> Error {
    Error::Invalid(e)
}

pub fn register(registry: &mut Registry, app: &tauri::AppHandle) -> ceevee_core::Result<()> {
    let a = app.clone();
    registry.register(FnTool::new(
        ToolSpec {
            name: "sheet.status",
            description: "Say what is in the spreadsheet of jobs the person opened: how many jobs, how many links are still posted, closed or unchecked, and whether the check is still running. Use it before adding.",
            risk: Risk::Read,
            input_schema: json!({ "type": "object", "properties": {} }),
            action: None,
            untrusted_output: false,
        },
        move |_| {
            let app = a.clone();
            Box::pin(async move {
                let st = app.state::<Arc<SheetState>>();
        let g = st.session.lock().await;
                let s = g.as_ref().ok_or_else(|| tool_err("No spreadsheet is open. Ask the person to open one on the Jobs page.".into()))?;
                Ok(json!({ "summary": summary(s), "checking": s.progress.running.load(Ordering::Relaxed),
                           "checked": s.is_checked() }))
            })
        },
    ))?;
    let a = app.clone();
    registry.register(FnTool::new(
        ToolSpec {
            name: "sheet.companies",
            description: "List the companies in the open spreadsheet with how many jobs each has and whether it is already watched. The names come from the file.",
            risk: Risk::Read,
            input_schema: json!({ "type": "object", "properties": {} }),
            action: None,
            untrusted_output: true,
        },
        move |_| {
            let app = a.clone();
            Box::pin(async move {
                let db = app.state::<Db>();
                let st = app.state::<Arc<SheetState>>();
        let g = st.session.lock().await;
                let s = g.as_ref().ok_or_else(|| tool_err("No spreadsheet is open.".into()))?;
                let companies: Vec<Value> = s
                    .companies(&db)
                    .await?
                    .into_iter()
                    .take(60)
                    .map(|c| json!({ "name": c.name, "jobs": c.jobs, "watched": c.watched }))
                    .collect();
                Ok(json!({ "companies": companies }))
            })
        },
    ))?;
    let a = app.clone();
    registry.register(FnTool::new(
        ToolSpec {
            name: "sheet.check",
            description: "Start checking whether each job link in the open spreadsheet is still posted. Runs in the background; call sheet.status later.",
            risk: Risk::Act,
            input_schema: json!({ "type": "object", "properties": {} }),
            action: Some("sheet.check"),
            untrusted_output: false,
        },
        move |_| {
            let app = a.clone();
            Box::pin(async move {
                start_check(&app).await.map_err(tool_err)?;
                Ok(json!({ "started": true }))
            })
        },
    ))?;
    let a = app.clone();
    registry.register(FnTool::new(
        ToolSpec {
            name: "sheet.add_jobs",
            description: "Add the jobs from the open spreadsheet that are still posted (or whose link was repaired) and not already in CeeVee. Closed jobs are left out. Run only after the check has finished.",
            risk: Risk::Act,
            input_schema: json!({ "type": "object", "properties": {} }),
            action: Some("sheet.add_jobs"),
            untrusted_output: false,
        },
        move |_| {
            let app = a.clone();
            Box::pin(async move {
                {
                    let st = app.state::<Arc<SheetState>>();
        let g = st.session.lock().await;
                    let s = g.as_ref().ok_or_else(|| tool_err("No spreadsheet is open.".into()))?;
                    if !s.is_checked() {
                        return Err(tool_err("The links have not been checked yet. Run sheet.check and wait for it to finish.".into()));
                    }
                }
                let r = add_chosen(&app, None).await.map_err(tool_err)?;
                Ok(json!({ "added": r.added, "already_there": r.existing, "message": r.message }))
            })
        },
    ))?;
    let a = app.clone();
    registry.register(FnTool::new(
        ToolSpec {
            name: "sheet.watch_companies",
            description: "Watch companies from the open spreadsheet and find their job boards. Give the names to watch, or leave it empty to watch all of them.",
            risk: Risk::Act,
            input_schema: json!({
                "type": "object",
                "properties": { "names": { "type": "array", "items": { "type": "string" } } }
            }),
            action: Some("sheet.watch_companies"),
            untrusted_output: false,
        },
        move |v| {
            let app = a.clone();
            Box::pin(async move {
                let names: Vec<String> = match v.get("names").and_then(Value::as_array) {
                    Some(n) if !n.is_empty() => n.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
                    _ => {
                        let db = app.state::<Db>();
                        let st = app.state::<Arc<SheetState>>();
        let g = st.session.lock().await;
                        let s = g.as_ref().ok_or_else(|| tool_err("No spreadsheet is open.".into()))?;
                        s.companies(&db).await?.into_iter().filter(|c| !c.watched).map(|c| c.name).collect()
                    }
                };
                let done = watch_named(&app, names).await.map_err(tool_err)?;
                let found = done.iter().filter(|w| !w.board.is_empty()).count();
                Ok(json!({ "watching": done.len(), "boards_found": found,
                           "without_board": done.iter().filter(|w| w.board.is_empty()).map(|w| w.name.clone()).collect::<Vec<_>>() }))
            })
        },
    ))?;
    Ok(())
}
