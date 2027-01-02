//! The tools every agent can be given. They sit on the feature crates and are registered once at
//! start-up. Reading tools run freely; anything that changes your data is a draft you can undo.

use ceevee_core::{Error, Result};
use ceevee_db::Db;
use ceevee_search::categories::{self, Criteria};
use ceevee_search::postings::{self, State};
use serde_json::{json, Value};

use crate::tools::{FnTool, Registry, Risk, ToolSpec};

fn id_of(v: &Value) -> Result<i64> {
    v.get("id")
        .and_then(Value::as_i64)
        .ok_or_else(|| Error::Invalid("id must be a whole number".into()))
}

/// Register the built-in tools on `registry`.
pub fn register_all(registry: &mut Registry, db: &Db) -> Result<()> {
    let id_schema = json!({
        "type": "object",
        "required": ["id"],
        "properties": {"id": {"type": "integer", "minimum": 1}}
    });

    let d = db.clone();
    registry.register(FnTool::new(
        ToolSpec {
            name: "search.list_jobs",
            description:
                "List the newest jobs that have not been dismissed, best match first among equals.",
            risk: Risk::Read,
            input_schema: json!({
                "type": "object",
                "properties": {"limit": {"type": "integer", "minimum": 1, "maximum": 100}}
            }),
            action: None,
            untrusted_output: true,
        },
        move |v| {
            let d = d.clone();
            Box::pin(async move {
                let limit = v.get("limit").and_then(Value::as_i64).unwrap_or(25);
                let rows = postings::recent(&d, limit).await?;
                serde_json::to_value(rows).map_err(|e| Error::Other(e.to_string()))
            })
        },
    ))?;

    let d = db.clone();
    registry.register(FnTool::new(
        ToolSpec {
            name: "search.get_posting",
            description: "Read one job posting in full, including its description.",
            risk: Risk::Read,
            input_schema: id_schema.clone(),
            action: None,
            untrusted_output: true,
        },
        move |v| {
            let d = d.clone();
            Box::pin(async move {
                let p = postings::get(&d, id_of(&v)?).await?;
                serde_json::to_value(p).map_err(|e| Error::Other(e.to_string()))
            })
        },
    ))?;

    for (name, description, state) in [
        ("search.save_posting", "Mark a job as saved.", State::Saved),
        (
            "search.dismiss_posting",
            "Hide a job from the list. It can be brought back.",
            State::Dismissed,
        ),
    ] {
        let d = db.clone();
        registry.register(FnTool::new(
            ToolSpec {
                name,
                description,
                risk: Risk::Draft,
                input_schema: id_schema.clone(),
                action: None,
                untrusted_output: false,
            },
            move |v| {
                let d = d.clone();
                Box::pin(async move {
                    let id = id_of(&v)?;
                    postings::set_state(&d, id, state).await?;
                    Ok(json!({"id": id, "state": format!("{state:?}").to_lowercase()}))
                })
            },
        ))?;
    }
    registry.register(FnTool::new(
        ToolSpec {
            name: "jobtypes.list",
            description:
                "List the kinds of job the person is looking for, with what each one matches.",
            risk: Risk::Read,
            input_schema: json!({"type": "object", "properties": {}}),
            action: None,
            untrusted_output: false,
        },
        {
            let d = db.clone();
            move |_| {
                let d = d.clone();
                Box::pin(async move {
                    let rows = categories::list(&d).await?;
                    serde_json::to_value(rows).map_err(|e| Error::Other(e.to_string()))
                })
            }
        },
    ))?;

    let d = db.clone();
    registry.register(FnTool::new(
        ToolSpec {
            name: "jobtypes.suggest",
            description: "Suggest job types to add, guessed from the person's job emails, applications and profile. Jobs only appear when they fit a job type. Offer these, then create the ones they pick.",
            risk: Risk::Read,
            input_schema: json!({"type": "object", "properties": {}}),
            action: None,
            untrusted_output: false,
        },
        move |_| {
            let d = d.clone();
            Box::pin(async move {
                let rows = ceevee_search::relevance::suggest_job_types(&d).await?;
                serde_json::to_value(rows).map_err(|e| Error::Other(e.to_string()))
            })
        },
    ))?;

    let strings = json!({"type": "array", "items": {"type": "string"}});
    registry.register(FnTool::new(
        ToolSpec {
            name: "jobtypes.create",
            description: "Add a kind of job to look for: a name plus titles, keywords, places and words to avoid.",
            risk: Risk::Act,
            input_schema: json!({
                "type": "object",
                "required": ["name"],
                "properties": {
                    "name": {"type": "string"},
                    "titles": strings,
                    "keywords": strings,
                    "locations": strings,
                    "remote_ok": {"type": "boolean"},
                    "avoid": strings
                }
            }),
            action: Some("jobtypes.create"),
            untrusted_output: false,
        },
        {
            let d = db.clone();
            move |v| {
                let d = d.clone();
                Box::pin(async move {
                    let name = v
                        .get("name")
                        .and_then(Value::as_str)
                        .ok_or_else(|| Error::Invalid("name must be text".into()))?
                        .to_string();
                    let criteria: Criteria = serde_json::from_value(v)
                        .map_err(|e| Error::Invalid(format!("criteria: {e}")))?;
                    let made = categories::create(&d, &name, &criteria).await?;
                    serde_json::to_value(made).map_err(|e| Error::Other(e.to_string()))
                })
            }
        },
    ))?;

    registry.register(FnTool::new(
        ToolSpec {
            name: "jobtypes.set_active",
            description: "Turn a job type on or off. Off job types are not used to score jobs.",
            risk: Risk::Act,
            input_schema: json!({
                "type": "object",
                "required": ["id", "active"],
                "properties": {
                    "id": {"type": "integer", "minimum": 1},
                    "active": {"type": "boolean"}
                }
            }),
            action: Some("jobtypes.set_active"),
            untrusted_output: false,
        },
        {
            let d = db.clone();
            move |v| {
                let d = d.clone();
                Box::pin(async move {
                    let id = id_of(&v)?;
                    let active = v
                        .get("active")
                        .and_then(Value::as_bool)
                        .ok_or_else(|| Error::Invalid("active must be true or false".into()))?;
                    categories::set_active(&d, id, active).await?;
                    Ok(json!({"id": id, "active": active}))
                })
            }
        },
    ))?;
    registry.register(FnTool::new(
        ToolSpec {
            name: "companies.list",
            description:
                "List the companies the person watches, with the job board found for each.",
            risk: Risk::Read,
            input_schema: json!({"type": "object", "properties": {}}),
            action: None,
            untrusted_output: false,
        },
        {
            let d = db.clone();
            move |_| {
                let d = d.clone();
                Box::pin(async move {
                    let rows: Vec<_> = ceevee_search::companies::list(&d)
                        .await?
                        .into_iter()
                        .filter(|c| c.status == ceevee_search::companies::Status::Watchlist)
                        .collect();
                    serde_json::to_value(rows).map_err(|e| Error::Other(e.to_string()))
                })
            }
        },
    ))?;

    registry.register(FnTool::new(
        ToolSpec {
            name: "companies.watch",
            description: "Watch a company: CeeVee looks for its jobs on every search. Give the company name and, if the person gave one, a link to its careers page. The job board is found automatically.",
            risk: Risk::Act,
            input_schema: json!({
                "type": "object",
                "required": ["name"],
                "properties": {
                    "name": {"type": "string"},
                    "link": {"type": "string"}
                }
            }),
            action: Some("companies.watch"),
            untrusted_output: false,
        },
        {
            let d = db.clone();
            move |v| {
                let d = d.clone();
                Box::pin(async move {
                    let name = v
                        .get("name")
                        .and_then(Value::as_str)
                        .ok_or_else(|| Error::Invalid("name must be text".into()))?
                        .to_string();
                    let link = v.get("link").and_then(Value::as_str).map(str::to_string);
                    let fetcher = ceevee_search::sources::HttpFetcher::new()?;
                    let a = ceevee_search::resolve::add_watched(&d, &fetcher, &name, link.as_deref())
                        .await?;
                    Ok(json!({
                        "id": a.company.id,
                        "name": a.company.name,
                        "board": a.board.map(|b| b.kind.as_str()),
                        "note": a.note,
                    }))
                })
            }
        },
    ))?;

    registry.register(FnTool::new(
        ToolSpec {
            name: "companies.unwatch",
            description: "Stop watching a company. Jobs already found stay.",
            risk: Risk::Act,
            input_schema: json!({
                "type": "object",
                "required": ["id"],
                "properties": {"id": {"type": "integer", "minimum": 1}}
            }),
            action: Some("companies.unwatch"),
            untrusted_output: false,
        },
        {
            let d = db.clone();
            move |v| {
                let d = d.clone();
                Box::pin(async move {
                    let id = id_of(&v)?;
                    ceevee_search::companies::unwatch(&d, id).await?;
                    Ok(json!({"id": id}))
                })
            }
        },
    ))?;

    registry.register(FnTool::new(
        ToolSpec {
            name: "boards.add",
            description: "Follow a job site or a saved search the person names, such as Indeed, LinkedIn, Dice or a careers page. CeeVee picks the best way: it reads supported board systems directly, reads the job alert emails of Indeed and LinkedIn, or says it cannot follow the site yet. Pass the site name or the link exactly as the person gave it, and tell the person the result's message and steps.",
            risk: Risk::Act,
            input_schema: json!({
                "type": "object",
                "required": ["site"],
                "properties": {"site": {"type": "string"}}
            }),
            action: Some("boards.add"),
            untrusted_output: false,
        },
        {
            let d = db.clone();
            move |v| {
                let d = d.clone();
                Box::pin(async move {
                    let site = v
                        .get("site")
                        .and_then(Value::as_str)
                        .ok_or_else(|| Error::Invalid("site must be text".into()))?
                        .to_string();
                    let fetcher = ceevee_search::sources::HttpFetcher::new()?;
                    let out = ceevee_search::boards::add(
                        &d,
                        &fetcher,
                        &site,
                        &ceevee_search::sources::now_iso(),
                    )
                    .await?;
                    Ok(json!({
                        "method": out.plan.method.as_str(),
                        "name": out.plan.name,
                        "message": out.message,
                        "steps": out.plan.steps,
                    }))
                })
            }
        },
    ))?;
    Ok(())
}

#[cfg(test)]
mod tests;
