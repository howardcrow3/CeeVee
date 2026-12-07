//! The tools. Reading is open to a connected AI app; changing is only ever a proposal.

use ceevee_db::Db;
use ceevee_search::tracking::{self, Cause, Status};
use ceevee_search::{companies, postings};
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
