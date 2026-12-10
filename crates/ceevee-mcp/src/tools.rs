//! The tools. Reading is open to a connected AI app; changing is only ever a proposal.

use ceevee_db::Db;
use ceevee_search::tracking::{self, Cause, Status};
use ceevee_search::{companies, postings, tracker_export};
use serde_json::{json, Value};

pub fn list() -> Vec<Value> {
    let none = json!({ "type": "object", "properties": {} });
    vec![
        json!({
            "name": "list_jobs",
            "description": "Recently found job postings, newest first.",
            "inputSchema": { "type": "object", "properties": {
                "limit": { "type": "integer", "minimum": 1, "maximum": 200, "description": "How many to return (default 50)." } } },
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "get_job",
            "description": "One job posting with its full description.",
            "inputSchema": { "type": "object", "properties": { "id": { "type": "integer" } }, "required": ["id"] },
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "list_applications",
            "description": "The user's applications, optionally only one status (draft, sent, screening, interview, offer, accepted, rejected, declined, withdrawn).",
            "inputSchema": { "type": "object", "properties": { "status": { "type": "string" } } },
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "export_applications_csv",
            "description": "All of the user's applications as CSV text (Company, Job Title, Status, Applied, Interview, Deadline, Follow up, Excitement, Location, Job URL, Added), for a spreadsheet or another tracker.",
            "inputSchema": none,
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "list_due_applications",
            "description": "Open applications whose follow-up date has come, or whose deadline is within the next few days (default 3) or past. Soonest first; days is negative when already past.",
            "inputSchema": { "type": "object", "properties": { "soon_days": { "type": "integer", "minimum": 0, "maximum": 60 } } },
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "get_application",
            "description": "One application with its status history.",
            "inputSchema": { "type": "object", "properties": { "id": { "type": "integer" } }, "required": ["id"] },
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "list_companies",
            "description": "Companies the user knows about, and whether each is watched or blocked.",
            "inputSchema": none,
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "get_profile",
            "description": "The user's contact details, summary and skills.",
            "inputSchema": none,
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "list_documents",
            "description": "The user's saved resumes and cover letters (titles and kinds), newest first. Optionally only one application's.",
            "inputSchema": { "type": "object", "properties": { "application_id": { "type": "integer" } } },
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "get_document",
            "description": "One document with its current text: resume JSON or cover letter Markdown.",
            "inputSchema": { "type": "object", "properties": { "id": { "type": "integer" } }, "required": ["id"] },
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "list_job_types",
            "description": "The kinds of job the user searches for (titles, keywords, places) and whether each is active.",
            "inputSchema": none,
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "propose_add_job",
            "description": "Ask CeeVee to add a job from a link to its posting. Nothing is added yet: the user approves it in CeeVee, which then reads the posting.",
            "inputSchema": { "type": "object", "properties": {
                "url": { "type": "string" },
                "reason": { "type": "string" } }, "required": ["url"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": false }
        }),
        json!({
            "name": "propose_run_search",
            "description": "Ask CeeVee to search for new jobs across the user's job types and watched companies. It runs only after the user approves it in CeeVee.",
            "inputSchema": { "type": "object", "properties": { "reason": { "type": "string" } } },
            "annotations": { "readOnlyHint": false, "destructiveHint": false }
        }),
        json!({
            "name": "propose_application_status",
            "description": "Ask to move an application to a new status. This does not change anything: it adds a request the user approves or skips inside CeeVee.",
            "inputSchema": { "type": "object", "properties": {
                "application_id": { "type": "integer" },
                "status": { "type": "string" },
                "reason": { "type": "string", "description": "Why, in a sentence the user will read." } },
                "required": ["application_id", "status"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": false }
        }),
    ]
}

pub fn exists(name: &str) -> bool {
    list().iter().any(|t| t["name"] == name)
}

fn to_json<T: serde::Serialize>(v: &T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| e.to_string())
}

fn int(args: &Value, key: &str) -> Result<i64, String> {
    args[key]
        .as_i64()
        .ok_or_else(|| format!("{key} must be a whole number"))
}

pub async fn call(db: &Db, name: &str, args: &Value) -> Result<Value, String> {
    let e = |e: ceevee_core::Error| e.to_string();
    match name {
        "list_jobs" => {
            let limit = args["limit"].as_i64().unwrap_or(50).clamp(1, 200);
            to_json(&postings::recent(db, limit).await.map_err(e)?)
        }
        "get_job" => to_json(&postings::get(db, int(args, "id")?).await.map_err(e)?),
        "list_applications" => {
            let status = match args["status"].as_str() {
                Some(s) => Some(Status::parse(s).map_err(e)?),
                None => None,
            };
            let filter = tracking::Filter {
                status,
                ..Default::default()
            };
            to_json(&tracking::list(db, &filter).await.map_err(e)?)
        }
        "export_applications_csv" => Ok(json!({
            "csv": tracker_export::export_csv(db).await.map_err(e)?
        })),
        "list_due_applications" => {
            let soon = args["soon_days"].as_i64().unwrap_or(3).clamp(0, 60);
            let today = ceevee_search::sources::now_iso();
            to_json(&tracking::due(db, &today[..10], soon).await.map_err(e)?)
        }
        "get_application" => {
            let id = int(args, "id")?;
            let app = tracking::get(db, id).await.map_err(e)?;
            let history = tracking::history(db, id).await.map_err(e)?;
            Ok(json!({ "application": app, "history": history }))
        }
        "list_companies" => to_json(&companies::list(db).await.map_err(e)?),
        "get_profile" => {
            let basics = ceevee_profile::repo::get_basics(db).await.map_err(e)?;
            let skills = ceevee_profile::repo::list_skills(db).await.map_err(e)?;
            Ok(json!({ "basics": basics, "skills": skills }))
        }
        "list_documents" => {
            let app_id = args["application_id"].as_i64();
            let docs = ceevee_docs::store::list(db, None, app_id)
                .await
                .map_err(e)?;
            Ok(Value::Array(
                docs.into_iter()
                    .map(|d| json!({ "id": d.id, "kind": d.kind.as_str(), "title": d.title, "application_id": d.application_id }))
                    .collect(),
            ))
        }
        "get_document" => {
            let id = int(args, "id")?;
            let d = ceevee_docs::store::get(db, id).await.map_err(e)?;
            let v = ceevee_docs::store::current(db, id).await.map_err(e)?;
            Ok(
                json!({ "id": d.id, "kind": d.kind.as_str(), "title": d.title,
                "application_id": d.application_id, "content": v.content }),
            )
        }
        "list_job_types" => to_json(&ceevee_search::categories::list(db).await.map_err(e)?),
        "propose_add_job" => {
            let url = ceevee_search::link::validate_url(args["url"].as_str().unwrap_or_default())
                .map_err(e)?;
            queue(db, crate::KIND_ADD_JOB, json!({ "url": url.as_str(), "reason": args["reason"].as_str().unwrap_or_default() })).await
        }
        "propose_run_search" => {
            queue(
                db,
                crate::KIND_RUN_SEARCH,
                json!({ "reason": args["reason"].as_str().unwrap_or_default() }),
            )
            .await
        }
        "propose_application_status" => {
            let id = int(args, "application_id")?;
            let to = Status::parse(args["status"].as_str().unwrap_or_default()).map_err(e)?;
            let app = tracking::get(db, id).await.map_err(e)?;
            if app.status == to || !app.status.can_move_to(to) {
                return Err(format!(
                    "an application cannot move from {} to {}",
                    app.status.as_str(),
                    to.as_str()
                ));
            }
            // The user's own setting for `application.status` can switch this off entirely.
            if ceevee_mail::status::mode_for(db, app.category_id, to)
                .await
                .map_err(e)?
                == ceevee_mail::status::Mode::Off
            {
                return Err("the user has turned off status changes".into());
            }
            let reason = args["reason"].as_str().unwrap_or_default();
            let payload = json!({
                "application_id": id, "to": to.as_str(), "reason": reason, "source": "mcp",
            });
            let proposal: i64 = sqlx::query_scalar(
                "INSERT INTO proposal(kind, payload) VALUES (?, ?) RETURNING id",
            )
            .bind(crate::PROPOSAL_KIND)
            .bind(payload.to_string())
            .fetch_one(db.pool())
            .await
            .map_err(|x| x.to_string())?;
            Ok(json!({
                "queued": true,
                "proposal_id": proposal,
                "note": "Nothing changed yet. The user will see this in CeeVee and can approve or skip it."
            }))
        }
        _ => Err(format!("unknown tool {name}")),
    }
}

/// Carry out an approved `mcp_status` proposal.
pub async fn apply_proposal(db: &Db, payload: &Value, now: &str) -> ceevee_core::Result<()> {
    let id = payload["application_id"]
        .as_i64()
        .ok_or_else(|| ceevee_core::Error::Invalid("proposal has no application".into()))?;
    let to = Status::parse(payload["to"].as_str().unwrap_or_default())?;
    tracking::set_status(db, id, to, Cause::Agent, now).await?;
    Ok(())
}

/// Add a proposal for the user to approve, unless an identical one is already waiting.
async fn queue(db: &Db, kind: &str, payload: Value) -> Result<Value, String> {
    let open: Option<i64> = sqlx::query_scalar(
        "SELECT id FROM proposal WHERE kind = ? AND state = 'pending' \
         AND COALESCE(json_extract(payload, '$.url'), '') = ?",
    )
    .bind(kind)
    .bind(payload["url"].as_str().unwrap_or_default())
    .fetch_optional(db.pool())
    .await
    .map_err(|x| x.to_string())?;
    let id = match open {
        Some(id) => id,
        None => {
            sqlx::query_scalar("INSERT INTO proposal(kind, payload) VALUES (?, ?) RETURNING id")
                .bind(kind)
                .bind(payload.to_string())
                .fetch_one(db.pool())
                .await
                .map_err(|x| x.to_string())?
        }
    };
    Ok(json!({ "queued": true, "proposal_id": id,
        "note": "Nothing happened yet. The user will see this in CeeVee and can approve or skip it." }))
}
