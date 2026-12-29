//! The `apply.prepare` and `apply.submit` tools.
//!
//! `apply.prepare` opens a job posting in the person's own Chrome or Edge, fills in the form from
//! their profile and resume, and leaves the window open for them to check. By default it stops
//! there. `apply.submit` presses the final submit button in that window; it runs only when the
//! person approved it in the approvals queue. If the person chose Automatic applying, `prepare`
//! submits by itself when the form is complete and has no answer worth a second look.
//!
//! The browser profile is the person's own, so they sign in to job sites in that window and
//! CeeVee never types a password. A sign-in page, a CAPTCHA or a form with more steps hands the
//! window back to the person.

use std::sync::{Arc, Mutex};

use ceevee_agent::tools::{FnTool, Registry, Risk, ToolSpec};
use ceevee_apply::check::Checklist;
use ceevee_apply::chrome::{find_browser, ChromeDriver};
use ceevee_apply::engine::fill_application;
use ceevee_apply::submit::{auto_submit_ok, submit_application, unsupported_note, Outcome};
use ceevee_core::{Error, Result};
use ceevee_db::Db;
use serde_json::{json, Value};
use tauri::Manager;

/// A window that was opened and is waiting for the person. Dropping one would close it.
struct Window {
    posting_id: i64,
    application_id: Option<i64>,
    resume_version_id: Option<i64>,
    cover_letter_version_id: Option<i64>,
    url: String,
    ats: String,
    checklist: Checklist,
    unsupported: Vec<String>,
    driver: ChromeDriver,
}

#[derive(Default)]
pub struct OpenWindows(Mutex<Vec<Window>>);

pub const ACTION: &str = "apply.prepare";
pub const SUBMIT: &str = "apply.submit";
const LEVEL_KEY: &str = "apply.level";

/// Whether the person chose to let CeeVee apply without asking each time. Off unless they did.
pub async fn auto_apply(db: &Db) -> bool {
    matches!(db.get_setting(LEVEL_KEY).await, Ok(Some(v)) if v == "auto")
}

pub async fn set_auto_apply(db: &Db, on: bool) -> Result<()> {
    db.set_setting(LEVEL_KEY, if on { "auto" } else { "ask" })
        .await
}

pub fn register(registry: &mut Registry, app: &tauri::AppHandle, db: &Db) -> Result<()> {
    let windows = Arc::new(OpenWindows::default());
    let app = app.clone();
    let db_for_submit = db.clone();
    let db = db.clone();
    let keep = windows.clone();
    registry.register(FnTool::new(
        ToolSpec {
            name: ACTION,
            description: "Open a job posting in the browser and fill in the application form. \
                          Stops before the final submit; the person reviews and submits.",
            risk: Risk::Act,
            input_schema: json!({
                "type": "object",
                "required": ["id"],
                "properties": {"id": {"type": "integer", "minimum": 1}}
            }),
            action: Some(ACTION),
            untrusted_output: true,
        },
        move |v| {
            let (app, db, keep) = (app.clone(), db.clone(), keep.clone());
            Box::pin(async move { prepare(&app, &db, &keep, &v).await })
        },
    ))?;
    let (db, keep) = (db_for_submit, windows.clone());
    registry.register(FnTool::new(
        ToolSpec {
            name: SUBMIT,
            description: "Press the final Submit button on an application that apply.prepare \
                          filled in and left open. Only when the form is complete.",
            risk: Risk::Act,
            input_schema: json!({
                "type": "object",
                "required": ["id"],
                "properties": {"id": {"type": "integer", "minimum": 1}}
            }),
            action: Some(SUBMIT),
            untrusted_output: false,
        },
        move |v| {
            let (db, keep) = (db.clone(), keep.clone());
            Box::pin(async move { submit(&db, &keep, &v).await })
        },
    ))?;
    drop(windows);
    Ok(())
}

/// Press submit in the window for posting `id` and record what happened. `strict` also refuses a
/// form with a sensitive or salary answer, or a document that says something the profile does not, for
/// use when nobody read it first.
async fn submit_window(db: &Db, keep: &OpenWindows, id: i64, strict: bool) -> Result<Value> {
    let mut w = {
        let mut all = keep.0.lock().map_err(|e| Error::Other(e.to_string()))?;
        let at = all
            .iter()
            .position(|w| w.posting_id == id)
            .ok_or_else(|| Error::Invalid("Open this application first, then submit it.".into()))?;
        all.remove(at)
    };
    let gate = if strict {
        auto_submit_ok(&w.checklist, &w.unsupported)
    } else if w.checklist.ready_to_submit {
        Ok(())
    } else {
        Err("a required answer is missing".to_string())
    };
    if let Err(why) = gate {
        keep.0
            .lock()
            .map_err(|e| Error::Other(e.to_string()))?
            .push(w);
        return Ok(json!({
            "submitted": false,
            "message": format!("Not submitted: {why}. The form is open for you to finish.")
        }));
    }
    let outcome = submit_application(&mut w.driver).await;
    let result = match &outcome {
        Ok(Outcome::Submitted) => {
            if let Err(e) = ceevee_search::record::save(
                db,
                &ceevee_search::record::NewRecord {
                    posting_id: w.posting_id,
                    application_id: w.application_id,
                    event: ceevee_search::record::Event::Submitted,
                    url: w.url.clone(),
                    ats: Some(w.ats.clone()),
                    resume_version_id: w.resume_version_id,
                    cover_letter_version_id: w.cover_letter_version_id,
                    filled: json!([]),
                    skipped: json!([]),
                },
            )
            .await
            {
                tracing::warn!("could not save the application record: {e}");
            }
            if let Some(app_id) = w.application_id {
                let now = ceevee_search::sources::now_iso();
                if let Err(e) = ceevee_search::tracking::set_status(
                    db,
                    app_id,
                    ceevee_search::tracking::Status::Sent,
                    ceevee_search::tracking::Cause::Agent,
                    &now,
                )
                .await
                {
                    tracing::warn!("could not mark the application as sent: {e}");
                }
            }
            json!({"submitted": true, "message": "Submitted. The site says the application was received."})
        }
        Ok(Outcome::Unconfirmed) => json!({
            "submitted": false,
            "message": "Pressed Submit, but the site did not say the application went through. Check the window."
        }),
        Ok(Outcome::NeedsYou(why) | Outcome::HeldUp(why)) => json!({
            "submitted": false,
            "message": format!("Not submitted: {why}.")
        }),
        Err(e) => json!({"submitted": false, "message": format!("Not submitted: {e}.")}),
    };
    // Whatever happened, the window stays open unless the application went through.
    if result["submitted"] != json!(true) {
        keep.0
            .lock()
            .map_err(|e| Error::Other(e.to_string()))?
            .push(w);
    } else {
        let _ = w.driver.close().await;
    }
    Ok(result)
}

async fn submit(db: &Db, keep: &OpenWindows, input: &Value) -> Result<Value> {
    let id = input
        .get("id")
        .and_then(Value::as_i64)
        .ok_or_else(|| Error::Invalid("id must be a whole number".into()))?;
    submit_window(db, keep, id, auto_apply(db).await).await
}

async fn prepare(
    app: &tauri::AppHandle,
    db: &Db,
    keep: &OpenWindows,
    input: &Value,
) -> Result<Value> {
    let id = input
        .get("id")
        .and_then(Value::as_i64)
        .ok_or_else(|| Error::Invalid("id must be a whole number".into()))?;
    let exe = find_browser().ok_or_else(|| {
        Error::Invalid("Install Google Chrome or Microsoft Edge to apply from CeeVee.".into())
    })?;
    let data = app
        .path()
        .app_data_dir()
        .map_err(|e| Error::Other(e.to_string()))?;
    let inputs = ceevee_agent::apply_prep::gather(
        db,
        id,
        &data.join("apply").join(id.to_string()),
        ceevee_docs::render::Paper::UsLetter,
    )
    .await?;
    let mut driver = ChromeDriver::launch(&exe, &data.join("browser-profile"), false).await?;
    let report = match fill_application(&mut driver, &inputs.url, &inputs.answers).await {
        Ok(r) => r,
        Err(e) => {
            let _ = driver.close().await;
            return Err(e);
        }
    };
    let filled: Vec<Value> = report
        .filled
        .iter()
        .map(|f| json!({"label": f.label, "value": f.value, "review": f.review}))
        .collect();
    let skipped: Vec<Value> = report
        .skipped
        .iter()
        .map(|s| json!({"label": s.label, "required": s.required, "reason": s.reason}))
        .collect();
    // The record is a convenience for the person; a failure to write it must not lose the window.
    if let Err(e) = ceevee_search::record::save(
        db,
        &ceevee_search::record::NewRecord {
            posting_id: inputs.posting_id,
            application_id: inputs.application_id,
            event: ceevee_search::record::Event::Prepared,
            url: report.url.clone(),
            ats: Some(report.ats.as_str().to_string()),
            resume_version_id: inputs.resume_version_id,
            cover_letter_version_id: inputs.cover_letter_version_id,
            filled: Value::Array(filled),
            skipped: Value::Array(skipped),
        },
    )
    .await
    {
        tracing::warn!("could not save the application record: {e}");
    }
    let checklist = report.checklist();
    {
        let mut all = keep.0.lock().map_err(|e| Error::Other(e.to_string()))?;
        // Preparing the same job again replaces its earlier window.
        all.retain(|w| w.posting_id != inputs.posting_id);
        all.push(Window {
            posting_id: inputs.posting_id,
            application_id: inputs.application_id,
            resume_version_id: inputs.resume_version_id,
            cover_letter_version_id: inputs.cover_letter_version_id,
            url: report.url.clone(),
            ats: report.ats.as_str().to_string(),
            checklist: checklist.clone(),
            unsupported: inputs.unsupported.clone(),
            driver,
        });
    }
    // With Automatic applying on, a complete form with nothing to double-check is sent now.
    let auto = if auto_apply(db).await {
        Some(submit_window(db, keep, inputs.posting_id, true).await?)
    } else {
        None
    };
    let message = match &auto {
        Some(a) => a["message"].as_str().unwrap_or_default().to_string(),
        None => {
            let documents = if inputs.cover_letter_title.is_some() {
                ", with your resume and cover letter for this job, and open"
            } else {
                " and open"
            };
            let check = unsupported_note(&inputs.unsupported)
                .map(|n| format!(" Read this first: {n}."))
                .unwrap_or_default();
            format!("The form is filled in{documents} in your browser.{check} Check it, then press Submit yourself or ask CeeVee to submit it.")
        }
    };
    let submitted = auto.as_ref().is_some_and(|a| a["submitted"] == json!(true));
    Ok(json!({
        "ats": report.ats.as_str(),
        "url": report.url,
        "resume": inputs.resume_title,
        "cover_letter": inputs.cover_letter_title,
        "filled": report.filled.iter().map(|f| json!({
            "label": f.label, "value": f.value, "review": f.review
        })).collect::<Vec<_>>(),
        "skipped": report.skipped.iter().map(|s| json!({
            "label": s.label, "required": s.required, "reason": s.reason
        })).collect::<Vec<_>>(),
        "missing_required": report.missing_required(),
        "checklist": checklist,
        "submitted": submitted,
        "message": message
    }))
}
