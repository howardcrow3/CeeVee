//! Add a job from a link: read the posting, fill in its details, keep it, and start the
//! application. The page is read with plain rules where it can be (structured data, Greenhouse
//! and Lever APIs) and by the local model where it cannot. Nothing is submitted.

use std::sync::Arc;

use ceevee_agent::tools::{FnTool, Registry, Risk, ToolSpec};
use ceevee_ai::task::{self, EXTRACT_POSTING};
use ceevee_ai::worker::Priority;
use ceevee_core::Error;

type Result<T, E = Error> = std::result::Result<T, E>;
use ceevee_db::Db;
use ceevee_docs::store::DocKind;
use ceevee_search::link::{self, Facts};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use specta::Type;
use tauri::Manager;

use crate::models::Engine;

pub const TOOL: &str = "jobs.add_from_link";

/// What was read from a link. Nothing is saved yet; the person checks and corrects it.
#[derive(Debug, Clone, Serialize, Type)]
pub struct LinkPreview {
    /// The address to keep, after redirects.
    pub url: String,
    pub title: String,
    pub company: String,
    pub location: String,
    pub pay: String,
    /// The posting's text, handed back when the job is added.
    pub body: String,
    /// `page` when the site's own data gave the details, `ai` when the local model read the text.
    pub read_by: String,
}

/// The few facts asked of the local model when a page has no structured data.
#[derive(Debug, Deserialize)]
struct Read {
    title: String,
    company: Option<String>,
    location: Option<String>,
    salary_min: Option<i64>,
    salary_max: Option<i64>,
}

fn pay_text(min: Option<i64>, max: Option<i64>) -> Option<String> {
    match (min.filter(|n| *n > 0), max.filter(|n| *n > 0)) {
        (Some(a), Some(b)) if a != b => Some(format!("{a}-{b} USD per year")),
        (Some(a), _) | (None, Some(a)) => Some(format!("{a} USD per year")),
        _ => None,
    }
}

/// Fill what the page left blank by asking the local model to read the posting text. A model
/// that is missing or fails leaves the page's own facts as they are.
async fn fill_with_ai(app: &tauri::AppHandle, facts: &mut Facts) -> bool {
    if facts.body.trim().is_empty() {
        return false;
    }
    let engine = app.state::<Arc<Engine>>();
    let Ok(worker) = crate::ai_cmd::worker(app, &engine).await else {
        return false;
    };
    let text = match &facts.title {
        Some(t) => format!("{t}\n{}", facts.body),
        None => facts.body.clone(),
    };
    let Ok(out) = task::run::<Read>(
        &worker,
        &EXTRACT_POSTING,
        &[("posting", text.as_str())],
        Priority::Interactive,
    )
    .await
    else {
        return false;
    };
    let r = out.value;
    let blank = |v: &Option<String>| v.as_deref().is_none_or(|s| s.trim().is_empty());
    if blank(&facts.title) {
        facts.title = Some(r.title);
    }
    if blank(&facts.company) {
        facts.company = r.company;
    }
    if blank(&facts.location) {
        facts.location = r.location;
    }
    if blank(&facts.pay) {
        facts.pay = pay_text(r.salary_min, r.salary_max);
    }
    true
}

/// Read a link into a preview. Saves nothing.
async fn read(app: &tauri::AppHandle, raw: &str) -> Result<LinkPreview> {
    let url = link::validate_url(raw)?;
    let (final_url, mut facts) = link::read(&url).await?;
    let mut read_by = "page";
    if !facts.structured && fill_with_ai(app, &mut facts).await {
        read_by = "ai";
    }
    if facts.title.is_none() && facts.body.trim().is_empty() {
        return Err(Error::Invalid(
            "CeeVee could not read a job from that page. Some sites only show the job after you sign in. Open it in your browser and copy the details in.".into(),
        ));
    }
    Ok(LinkPreview {
        url: final_url.to_string(),
        title: facts.title.unwrap_or_default(),
        company: facts.company.unwrap_or_default(),
        location: facts.location.unwrap_or_default(),
        pay: facts.pay.unwrap_or_default(),
        body: facts.body,
        read_by: read_by.into(),
    })
}

/// Read a job posting from a link and fill in its details. Saves nothing.
#[tauri::command]
#[specta::specta]
pub async fn read_job_link(app: tauri::AppHandle, url: String) -> Result<LinkPreview, String> {
    read(&app, &url).await.map_err(|e| e.to_string())
}

/// Read a posting from a link and keep it, for an approved request from an outside AI app.
pub(crate) async fn add_from_link(
    app: &tauri::AppHandle,
    db: &Db,
    url: &str,
) -> Result<(), String> {
    let p = read(app, url).await.map_err(|e| e.to_string())?;
    let u = link::validate_url(&p.url).map_err(|e| e.to_string())?;
    let facts = Facts {
        title: Some(p.title),
        company: Some(p.company),
        location: Some(p.location),
        pay: Some(p.pay),
        body: p.body,
        structured: true,
    };
    link::add(db, u.as_str(), &facts, &ceevee_search::sources::now_iso())
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// A job that was added.
#[derive(Debug, Clone, Serialize, Type)]
pub struct AddedJob {
    pub id: u32,
    /// The job was already in CeeVee, so nothing new was stored.
    pub duplicate: bool,
}

/// Keep a job from what the person confirmed in the form.
#[tauri::command]
#[specta::specta]
#[allow(clippy::too_many_arguments)]
pub async fn add_job(
    lic: tauri::State<'_, Arc<crate::license_cmd::Service>>,
    db: tauri::State<'_, Db>,
    url: String,
    title: String,
    company: String,
    location: String,
    pay: String,
    body: String,
) -> Result<AddedJob, String> {
    crate::license_cmd::require_write(&lic).await?;
    let u = link::validate_url(&url).map_err(|e| e.to_string())?;
    let facts = Facts {
        title: Some(title),
        company: Some(company),
        location: Some(location),
        pay: Some(pay),
        body,
        structured: true,
    };
    let a = link::add(&db, u.as_str(), &facts, &ceevee_search::sources::now_iso())
        .await
        .map_err(|e| e.to_string())?;
    Ok(AddedJob {
        id: u32::try_from(a.id).map_err(|e| e.to_string())?,
        duplicate: a.duplicate,
    })
}

/// What starting an application did, in plain sentences.
#[derive(Debug, Clone, Serialize, Type)]
pub struct StartResult {
    /// What was drafted and saved, and anything that could not be.
    pub notes: Vec<String>,
    /// The form filled in the browser, when it could be opened.
    pub prepared: Option<crate::commands::PrepareResult>,
    /// Why the form was not opened, when it was not.
    pub prepare_error: Option<String>,
}

/// Whether the application for this job already has a document of this kind.
async fn written_for(db: &Db, posting_id: i64, kind: DocKind) -> Result<bool> {
    let all =
        ceevee_search::tracking::list(db, &ceevee_search::tracking::Filter::default()).await?;
    let Some(app) = all.iter().find(|a| a.posting_id == Some(posting_id)) else {
        return Ok(false);
    };
    Ok(!ceevee_docs::store::list(db, Some(kind), Some(app.id))
        .await?
        .is_empty())
}

/// Write and save a cover letter and a tailored resume for a job. Drafts are always automatic;
/// what cannot be written is reported, not fatal.
async fn draft_both(app: &tauri::AppHandle, id: u32) -> Vec<String> {
    let mut notes = Vec::new();
    for (kind, stored, label) in [
        ("cover_letter", DocKind::CoverLetter, "cover letter"),
        (
            "tailored_resume",
            DocKind::TailoredResume,
            "tailored resume",
        ),
    ] {
        // What the person already has for this job may hold their own edits, so it is used as it is.
        match written_for(&app.state::<Db>(), i64::from(id), stored).await {
            Ok(true) => {
                notes.push(format!("Used the {label} you already have for this job."));
                continue;
            }
            Ok(false) => {}
            Err(e) => tracing::warn!("could not check for an earlier {label}: {e}"),
        }
        let draft = crate::commands::draft_for_job(
            app.clone(),
            app.state(),
            app.state(),
            id,
            kind.into(),
            String::new(),
        )
        .await;
        match draft {
            Ok(d) => {
                let flagged = d.flagged.len();
                match crate::commands::save_job_draft(
                    app.state(),
                    app.state(),
                    id,
                    kind.into(),
                    d.content,
                )
                .await
                {
                    Ok(_) if flagged > 0 => notes.push(format!(
                        "Saved a {label} in Documents. Check {flagged} line{} it flagged.",
                        if flagged == 1 { "" } else { "s" }
                    )),
                    Ok(_) => notes.push(format!("Saved a {label} in Documents.")),
                    Err(e) => notes.push(format!("Could not save the {label}: {e}")),
                }
            }
            Err(e) => notes.push(format!("Could not write the {label}: {e}")),
        }
    }
    notes
}

/// Draft this job's cover letter and resume, then open its form filled in. The person checks
/// the form and presses Submit.
#[tauri::command]
#[specta::specta]
pub async fn start_application(app: tauri::AppHandle, id: u32) -> Result<StartResult, String> {
    let notes = draft_both(&app, id).await;
    let prepared =
        crate::commands::prepare_application(app.state(), app.state(), app.state(), id).await;
    let (prepared, prepare_error) = match prepared {
        Ok(p) => (Some(p), None),
        Err(e) => (None, Some(e)),
    };
    Ok(StartResult {
        notes,
        prepared,
        prepare_error,
    })
}

/// Write the documents for a job in the batch, before its form is read. What could not be written is
/// logged; the application then goes with the base resume, and the person sees that before approving.
pub(crate) async fn write_documents(app: &tauri::AppHandle, id: u32) {
    for note in draft_both(app, id).await {
        tracing::info!("batch documents: {note}");
    }
}

/// Register the chat tool. It adds the job and drafts its documents; opening the application
/// form is a separate `apply.prepare` step that waits for approval.
pub fn register(registry: &mut Registry, app: &tauri::AppHandle) -> Result<()> {
    let app = app.clone();
    registry.register(FnTool::new(
        ToolSpec {
            name: TOOL,
            description: "Add a job from a link the person gave: read the posting, keep it, and \
                          write a cover letter and tailored resume. Returns the job's id.",
            risk: Risk::Act,
            input_schema: json!({
                "type": "object",
                "required": ["url"],
                "properties": {"url": {"type": "string"}}
            }),
            action: Some(TOOL),
            untrusted_output: true,
        },
        move |v| {
            let app = app.clone();
            Box::pin(async move { add_from_chat(&app, &v).await })
        },
    ))?;
    Ok(())
}

async fn add_from_chat(app: &tauri::AppHandle, input: &Value) -> Result<Value> {
    let url = input
        .get("url")
        .and_then(Value::as_str)
        .ok_or_else(|| Error::Invalid("url must be text".into()))?;
    let p = read(app, url).await?;
    let db = app.state::<Db>();
    let facts = Facts {
        title: Some(p.title.clone()),
        company: Some(p.company.clone()),
        location: Some(p.location.clone()),
        pay: Some(p.pay.clone()),
        body: p.body.clone(),
        structured: true,
    };
    let a = link::add(&db, &p.url, &facts, &ceevee_search::sources::now_iso()).await?;
    let id = u32::try_from(a.id).map_err(|e| Error::Other(e.to_string()))?;
    let notes = if a.duplicate {
        Vec::new()
    } else {
        draft_both(app, id).await
    };
    Ok(json!({
        "id": id,
        "title": p.title,
        "company": p.company,
        "already_added": a.duplicate,
        "notes": notes,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pay_reads_as_a_range_or_a_single_figure() {
        assert_eq!(
            pay_text(Some(150_000), Some(180_000)).as_deref(),
            Some("150000-180000 USD per year")
        );
        assert_eq!(
            pay_text(Some(90_000), Some(90_000)).as_deref(),
            Some("90000 USD per year")
        );
        assert_eq!(
            pay_text(None, Some(70_000)).as_deref(),
            Some("70000 USD per year")
        );
        assert_eq!(pay_text(None, None), None);
        assert_eq!(pay_text(Some(0), None), None);
    }
}
