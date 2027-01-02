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
            "description": "Recently found job postings, newest first. Each has `pay` when the posting states it: `text` (such as $120k-$160k), `extras` (bonus, equity, commission named by the posting; empty means salary only) and `top` (yearly dollars).",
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
            "description": "One application with its status history, its links (posting and application forms), its documents (read one with get_document) and the emails linked to it, oldest first (subject, sender, date and summary).",
            "inputSchema": { "type": "object", "properties": { "id": { "type": "integer" } }, "required": ["id"] },
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "get_interview_guide",
            "description": "The interview guide CeeVee made for one application (use the id from list_applications): what the company does, with the page each fact was read on, recent news about it with links and how to bring each story up, likely questions with the answers the user has written, stories from their resume, the interviewers the user added, and what to ask. What came from the employer's emails (steps of the process, people named in them) is left out and can only be seen in CeeVee. guide is null when none has been made yet. Changes nothing.",
            "inputSchema": { "type": "object", "properties": { "application_id": { "type": "integer" } }, "required": ["application_id"] },
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "list_batch",
            "description": "Jobs in the user's batch of applications, which CeeVee sends after the user approves them. Each has its state (queued, checking, review, approved, sending, sent, needs_you, failed), why it stopped, and how many required questions still need the user's answer. The answers themselves are not included. Changes nothing.",
            "inputSchema": none,
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "list_companies",
            "description": "Companies the user knows about, and whether each is watched or blocked.",
            "inputSchema": none,
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "list_job_boards",
            "description": "Job sites the user follows by email alert or browser capture (for example Indeed or LinkedIn), in addition to the companies they watch.",
            "inputSchema": none,
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "plan_job_board",
            "description": "How CeeVee would follow a job site or saved search: read it directly, read its job alert emails, or not at all. Changes nothing and is not counted.",
            "inputSchema": { "type": "object", "properties": { "site": { "type": "string" } }, "required": ["site"] },
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "get_profile",
            "description": "The user's profile, the source every resume and letter is built from: contact details, headline, summary, work history, education, skills and links, plus which saved documents use each part.",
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
            "name": "suggest_job_types",
            "description": "Job types worth adding, guessed from the user's job emails, applications and profile. Jobs only appear in CeeVee when they fit a job type. Changes nothing.",
            "inputSchema": none,
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "list_job_site_connectors",
            "description": "Job sites CeeVee searches through their own official connectors (Dice, ZipRecruiter) and whether each is on. Jobs from them still appear only when they fit a job type. Changes nothing.",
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
            "name": "propose_import_jobs",
            "description": "Ask CeeVee to import a list of job listings (for example from a spreadsheet export of a job site), given as CSV text with a header row (Company, Job Title, Location, a link column or links in the job title, and optionally descriptions). Nothing is added yet: the user approves it in CeeVee, which then checks every link is still posted, skips closed jobs and adds the rest. At most 500 jobs.",
            "inputSchema": { "type": "object", "properties": {
                "csv": { "type": "string" },
                "reason": { "type": "string" } }, "required": ["csv"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": false }
        }),
        json!({
            "name": "propose_watch_company",
            "description": "Ask CeeVee to watch a company and find its job board. Nothing happens yet: the user approves it in CeeVee, which then looks for the board. Give a careers link when the company's board is hard to guess.",
            "inputSchema": { "type": "object", "properties": {
                "name": { "type": "string" },
                "careers_link": { "type": "string", "description": "Optional web address of the company's careers page." },
                "reason": { "type": "string" } }, "required": ["name"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": false }
        }),
        json!({
            "name": "list_people",
            "description": "People in the user's network: name, where they work, tier (close, warm, weak), whether they are a headhunter or recruiter, tags and when last contacted. Contact details and notes are not included.",
            "inputSchema": { "type": "object", "properties": {
                "query": { "type": "string", "description": "Part of a name or company." },
                "tier": { "type": "string", "enum": ["close", "warm", "weak"] } } },
            "annotations": { "readOnlyHint": true }
        }),
        json!({
            "name": "propose_add_application",
            "description": "Ask CeeVee to start tracking an application the user made (company, job title, status). Nothing is added until the user approves it in CeeVee.",
            "inputSchema": { "type": "object", "properties": {
                "company": { "type": "string" }, "title": { "type": "string" },
                "status": { "type": "string", "description": "Default draft." },
                "reason": { "type": "string" } }, "required": ["company", "title"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": false }
        }),
        json!({
            "name": "propose_application_title",
            "description": "Ask CeeVee to correct the job title on an application. The user approves it in CeeVee first.",
            "inputSchema": { "type": "object", "properties": {
                "application_id": { "type": "integer" }, "title": { "type": "string" },
                "reason": { "type": "string" } }, "required": ["application_id", "title"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": false }
        }),
        json!({
            "name": "propose_dismiss_jobs",
            "description": "Ask CeeVee to hide several jobs the user is not interested in (up to 100). The user approves it in CeeVee first.",
            "inputSchema": { "type": "object", "properties": {
                "job_ids": { "type": "array", "items": { "type": "integer" }, "maxItems": 100 },
                "reason": { "type": "string" } }, "required": ["job_ids"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": true }
        }),
        json!({
            "name": "propose_move_to_network",
            "description": "Ask CeeVee to move an application it made from the user's mail to Network, because it is really a headhunter or search firm and not a job. The firm and the person who wrote join Network as a recruiter, and the entry leaves Applications. The user approves it in CeeVee first.",
            "inputSchema": { "type": "object", "properties": {
                "application_id": { "type": "integer" }, "reason": { "type": "string" } },
                "required": ["application_id"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": false }
        }),
        json!({
            "name": "propose_keep_all_found_jobs",
            "description": "Ask CeeVee to keep every job it found in the user's mail that still waits for a decision. Jobs the user marked Not mine stay out. The user approves it in CeeVee first.",
            "inputSchema": { "type": "object", "properties": { "reason": { "type": "string" } } },
            "annotations": { "readOnlyHint": false, "destructiveHint": false }
        }),
        json!({
            "name": "propose_dismiss_job_type",
            "description": "Ask CeeVee to stop suggesting a job type the user does not want (use the title from suggest_job_types). The user approves it in CeeVee first.",
            "inputSchema": { "type": "object", "properties": {
                "title": { "type": "string" }, "reason": { "type": "string" } }, "required": ["title"] },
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
        json!({
            "name": "propose_application_plan",
            "description": "Ask to set an application's deadline, follow-up date or excitement (1 to 5 stars). This does not change anything: it adds a request the user approves or skips inside CeeVee. Leave out a field to keep it as it is; send an empty string (or 0 for stars) to clear it.",
            "inputSchema": { "type": "object", "properties": {
                "application_id": { "type": "integer" },
                "deadline": { "type": "string", "description": "A date like 2026-12-31." },
                "follow_up_on": { "type": "string", "description": "A date like 2026-12-31." },
                "excitement": { "type": "integer", "description": "1 to 5 stars, or 0 to clear." },
                "reason": { "type": "string", "description": "Why, in a sentence the user will read." } },
                "required": ["application_id"] },
            "annotations": { "readOnlyHint": false, "destructiveHint": false }
        }),
        json!({
            "name": "propose_profile_change",
            "description": "Ask to change the user's profile (the source of every resume and letter): set contact details, a headline or a summary, add skills, add jobs or schools. This does not change anything: it adds a request the user approves or skips inside CeeVee. Jobs and schools already on the profile are not duplicated.",
            "inputSchema": { "type": "object", "properties": {
                "full_name": { "type": "string" }, "headline": { "type": "string" }, "email": { "type": "string" },
                "phone": { "type": "string" }, "location": { "type": "string" }, "summary": { "type": "string" },
                "add_skills": { "type": "array", "items": { "type": "string" } },
                "add_experience": { "type": "array", "items": { "type": "object", "properties": {
                    "title": { "type": "string" }, "organization": { "type": "string" }, "location": { "type": "string" },
                    "start_date": { "type": "string", "description": "Like 2021-03." }, "end_date": { "type": "string", "description": "Leave out if current." },
                    "bullets": { "type": "array", "items": { "type": "string" } } }, "required": ["title"] } },
                "add_education": { "type": "array", "items": { "type": "object", "properties": {
                    "title": { "type": "string", "description": "The degree, such as B.S., Industrial Engineering." }, "organization": { "type": "string", "description": "The school." },
                    "start_date": { "type": "string" }, "end_date": { "type": "string" } }, "required": ["title"] } },
                "reason": { "type": "string", "description": "Why, in a sentence the user will read." } } },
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

/// The batch of applications. How the person answered is left out, because it can hold things such as
/// their race or a disability.
async fn batch(db: &Db) -> Result<Value, String> {
    use sqlx::Row;
    let rows = sqlx::query(
        "SELECT b.posting_id, b.state, b.note, b.questions, p.title, c.name AS company \
         FROM batch_item b JOIN posting p ON p.id = b.posting_id \
         LEFT JOIN company c ON c.id = p.company_id ORDER BY b.id",
    )
    .fetch_all(db.pool())
    .await
    .map_err(|e| e.to_string())?;
    let line = |r: &sqlx::sqlite::SqliteRow| {
        let questions: Vec<Value> =
            serde_json::from_str(r.get("questions")).map_err(|e| e.to_string())?;
        let open = questions.iter().filter(|q| {
            q["required"] == true && q["answer"].as_str().is_none_or(|a| a.trim().is_empty())
        });
        Ok(json!({
            "job_id": r.get::<i64, _>("posting_id"),
            "title": r.get::<String, _>("title"),
            "company": r.get::<Option<String>, _>("company"),
            "state": r.get::<String, _>("state"),
            "note": r.get::<Option<String>, _>("note"),
            "questions_to_answer": open.count(),
        }))
    };
    rows.iter()
        .map(line)
        .collect::<Result<Vec<_>, _>>()
        .map(Value::from)
}

/// The interview guide, the people the user added and their practice answers. Whatever may have been
/// read from the employer's emails is left out: the steps, the format, and people found in them.
async fn interview_guide(db: &Db, id: i64) -> Result<Value, String> {
    use sqlx::Row;
    let e = |e: sqlx::Error| e.to_string();
    let app = tracking::get(db, id).await.map_err(|e| e.to_string())?;
    let content: Option<String> =
        sqlx::query_scalar("SELECT content FROM interview_guide WHERE application_id = ?")
            .bind(id)
            .fetch_optional(db.pool())
            .await
            .map_err(e)?;
    let mut guide: Value = match content {
        Some(c) => serde_json::from_str(&c).map_err(|e| e.to_string())?,
        None => Value::Null,
    };
    let people = sqlx::query(
        "SELECT name, role FROM interviewer \
         WHERE application_id = ? AND removed = 0 AND from_email = 0 ORDER BY id",
    )
    .bind(id)
    .fetch_all(db.pool())
    .await
    .map_err(e)?;
    let people: Vec<(String, String)> = people
        .iter()
        .map(|r| (r.get("name"), r.get("role")))
        .collect();
    if let Some(guide) = guide.as_object_mut() {
        guide.remove("steps");
        guide.remove("format");
        if let Some(asks) = guide.get_mut("asks").and_then(Value::as_array_mut) {
            asks.retain(|a| {
                let person = a["person"].as_str().unwrap_or_default();
                person.is_empty() || people.iter().any(|(name, _)| name == person)
            });
        }
    }
    let people: Vec<Value> = people
        .iter()
        .map(|(name, role)| json!({ "name": name, "role": role }))
        .collect();
    let answers: Vec<Value> = ceevee_docs::practice::notes(db, id)
        .await
        .map_err(|e| e.to_string())?
        .into_iter()
        .map(|n| json!({ "question": n.question, "answer": n.answer, "feedback": n.feedback }))
        .collect();
    Ok(json!({
        "application_id": id,
        "interview_at": app.next_interview_at,
        "interviewers": people,
        "guide": guide,
        "answers": answers,
    }))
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
            // Subject, sender, date and summary only: message bodies stay in the app.
            let emails: Vec<Value> = tracking::emails(db, id)
                .await
                .map_err(e)?
                .into_iter()
                .map(|m| json!({ "subject": m.subject, "from": m.from, "received_at": m.received_at, "summary": m.summary }))
                .collect();
            let mut links: Vec<Value> = Vec::new();
            if let Some(p) = app.posting_id {
                if let Ok(p) = ceevee_search::postings::get(db, p).await {
                    links.push(json!({ "label": "Job posting", "url": p.url }));
                }
            }
            for r in ceevee_search::record::list_for_application(db, id)
                .await
                .map_err(e)?
            {
                if !links.iter().any(|l| l["url"] == r.url.as_str()) {
                    links.push(json!({ "label": if r.event == "submitted" { "Application submitted here" } else { "Application form" }, "url": r.url }));
                }
            }
            let documents: Vec<Value> = ceevee_docs::store::list(db, None, Some(id))
                .await
                .map_err(e)?
                .into_iter()
                .map(|d| json!({ "id": d.id, "kind": d.kind.as_str(), "title": d.title }))
                .collect();
            Ok(
                json!({ "application": app, "history": history, "emails": emails, "links": links, "documents": documents }),
            )
        }
        "get_interview_guide" => interview_guide(db, int(args, "application_id")?).await,
        "list_batch" => batch(db).await,
        "list_companies" => to_json(&companies::list(db).await.map_err(e)?),
        "list_job_boards" => to_json(&ceevee_search::boards::followed(db).await.map_err(e)?),
        "plan_job_board" => {
            let site = args["site"].as_str().ok_or("site must be text")?;
            let p = ceevee_search::boards::plan(site);
            Ok(json!({
                "method": p.method.as_str(),
                "name": p.name,
                "steps": p.steps,
                "extension_too": p.extension_too,
            }))
        }
        "get_profile" => {
            // The same profile the Profile page shows, plus which saved documents use each part.
            let profile = ceevee_profile::view::load(db).await?;
            let used_by = ceevee_profile::view::usage(db).await?;
            let used_by: Vec<Value> = used_by
                .into_iter()
                .map(|u| {
                    let docs: Vec<Value> = u
                        .documents
                        .iter()
                        .map(|d| json!({ "id": d.id, "title": d.title, "kind": d.kind }))
                        .collect();
                    json!({ "section": u.section, "documents": docs })
                })
                .collect();
            Ok(json!({ "profile": profile, "used_by": used_by }))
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
        "list_job_site_connectors" => {
            let mut out = Vec::new();
            for site in ceevee_search::connectors::SITES {
                let on = ceevee_search::connectors::is_enabled(db, site)
                    .await
                    .map_err(e)?;
                out.push(json!({ "site": site.name(), "source": site.source(), "on": on, "needs_sign_in": site.auth() == ceevee_search::connectors::Auth::SignIn }));
            }
            // The open remote-job feeds are listed alongside: no sign-in, credit to the site.
            for feed in ceevee_search::remote_feeds::FEEDS {
                let on = ceevee_search::remote_feeds::is_enabled(db, feed)
                    .await
                    .map_err(e)?;
                out.push(json!({ "site": feed.name(), "source": feed.source(), "on": on, "needs_sign_in": false }));
            }
            to_json(&out)
        }
        "suggest_job_types" => to_json(
            &ceevee_search::relevance::suggest_job_types(db)
                .await
                .map_err(e)?,
        ),
        "propose_add_job" => {
            let url = ceevee_search::link::validate_url(args["url"].as_str().unwrap_or_default())
                .map_err(e)?;
            queue(db, crate::KIND_ADD_JOB, json!({ "url": url.as_str(), "reason": args["reason"].as_str().unwrap_or_default() })).await
        }
        "propose_import_jobs" => {
            let csv = args["csv"].as_str().unwrap_or_default();
            if csv.len() > 1_000_000 {
                return Err("the list is too large; send at most 500 jobs".into());
            }
            use ceevee_search::sheet_import as sheet;
            let table = sheet::read_text(csv).map_err(e)?;
            let found = sheet::extract(&table, &sheet::guess(&table))
                .candidates
                .len();
            if found == 0 {
                return Err("no jobs found: the first row must name the columns (Company, Job Title, and a link)".into());
            }
            if found > 500 {
                return Err("too many jobs; send at most 500 at a time".into());
            }
            let key = csv.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |h, b| {
                (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3)
            });
            queue(
                db,
                crate::KIND_IMPORT_JOBS,
                json!({ "url": format!("sheet:{key:x}"), "csv": csv, "jobs": found,
                        "reason": args["reason"].as_str().unwrap_or_default() }),
            )
            .await
        }
        "propose_watch_company" => {
            let name = args["name"].as_str().unwrap_or_default().trim();
            if name.is_empty() || name.len() > 200 {
                return Err("name must be a company name or careers link".into());
            }
            let link = args["careers_link"]
                .as_str()
                .map(str::trim)
                .filter(|l| !l.is_empty());
            if let Some(l) = link {
                ceevee_search::link::validate_url(l).map_err(e)?;
            }
            queue(
                db,
                crate::KIND_WATCH_COMPANY,
                json!({ "name": name, "link": link, "reason": args["reason"].as_str().unwrap_or_default() }),
            )
            .await
        }
        "list_people" => {
            let query = args["query"].as_str().filter(|q| !q.trim().is_empty());
            let tier = args["tier"].as_str();
            let people = ceevee_network::people::list(db, query, None)
                .await
                .map_err(e)?;
            Ok(Value::Array(
                people
                    .into_iter()
                    .filter(|p| tier.is_none_or(|t| p.tier.as_str() == t))
                    .take(200)
                    .map(|p| {
                        json!({ "id": p.id, "name": p.full_name, "company": p.company,
                        "title": p.title, "tier": p.tier.as_str(), "tags": p.tags,
                        "how_met": p.how_met, "last_contacted": p.last_contacted,
                        "recruiter": p.is_recruiter })
                    })
                    .collect(),
            ))
        }
        "propose_add_application" => {
            let company = args["company"].as_str().unwrap_or_default().trim();
            let title = args["title"].as_str().unwrap_or_default().trim();
            if company.is_empty() || title.is_empty() || company.len() > 200 || title.len() > 300 {
                return Err("company and title are required".into());
            }
            let status = Status::parse(args["status"].as_str().unwrap_or("draft")).map_err(e)?;
            queue(
                db,
                crate::KIND_ADD_APPLICATION,
                json!({ "company": company, "title": title, "status": status.as_str(),
                    "reason": args["reason"].as_str().unwrap_or_default() }),
            )
            .await
        }
        "propose_application_title" => {
            let id = int(args, "application_id")?;
            let title = args["title"].as_str().unwrap_or_default().trim();
            if title.is_empty() || title.len() > 300 {
                return Err("title is required".into());
            }
            tracking::get(db, id).await.map_err(e)?;
            queue(
                db,
                crate::KIND_APPLICATION_TITLE,
                json!({ "application_id": id, "title": title,
                    "reason": args["reason"].as_str().unwrap_or_default() }),
            )
            .await
        }
        "propose_dismiss_jobs" => {
            let ids: Vec<i64> = args["job_ids"]
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_i64).collect())
                .unwrap_or_default();
            if ids.is_empty() || ids.len() > 100 {
                return Err("give between 1 and 100 job ids".into());
            }
            queue(
                db,
                crate::KIND_DISMISS_JOBS,
                json!({ "job_ids": ids, "reason": args["reason"].as_str().unwrap_or_default() }),
            )
            .await
        }
        "propose_move_to_network" => {
            let id = int(args, "application_id")?;
            tracking::get(db, id).await.map_err(e)?;
            queue(
                db,
                crate::KIND_MOVE_TO_NETWORK,
                json!({ "application_id": id, "url": format!("application:{id}"),
                    "reason": args["reason"].as_str().unwrap_or_default() }),
            )
            .await
        }
        "propose_keep_all_found_jobs" => {
            queue(
                db,
                crate::KIND_KEEP_FOUND_JOBS,
                json!({ "reason": args["reason"].as_str().unwrap_or_default() }),
            )
            .await
        }
        "propose_dismiss_job_type" => {
            let title = args["title"].as_str().unwrap_or_default().trim();
            if title.is_empty() || title.len() > 100 {
                return Err("give the job type title to stop suggesting".into());
            }
            queue(
                db,
                crate::KIND_DISMISS_JOB_TYPE,
                json!({ "title": title, "url": format!("jobtype:{}", title.to_lowercase()),
                        "reason": args["reason"].as_str().unwrap_or_default() }),
            )
            .await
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
        "propose_application_plan" => {
            let id = int(args, "application_id")?;
            let app = tracking::get(db, id).await.map_err(e)?;
            let mut payload = json!({
                "application_id": id, "reason": args["reason"].as_str().unwrap_or_default(),
                "source": "mcp",
            });
            let mut plan = plan_of(&app);
            for (key, label) in [
                ("deadline", "the deadline"),
                ("follow_up_on", "the follow-up date"),
            ] {
                if let Some(v) = args.get(key).filter(|v| !v.is_null()) {
                    let v = v
                        .as_str()
                        .ok_or_else(|| format!("{key} must be text like 2026-12-31"))?;
                    let day = tracking::read_date(label, Some(v)).map_err(e)?;
                    payload[key] = json!(day.clone().unwrap_or_default());
                    if key == "deadline" {
                        plan.deadline = day
                    } else {
                        plan.follow_up_on = day
                    }
                }
            }
            if let Some(v) = args.get("excitement").filter(|v| !v.is_null()) {
                let n = v
                    .as_i64()
                    .ok_or("excitement must be a whole number from 1 to 5")?;
                payload["excitement"] = json!(n);
                plan.excitement = if n == 0 { None } else { Some(n) };
            }
            if payload.get("deadline").is_none()
                && payload.get("follow_up_on").is_none()
                && payload.get("excitement").is_none()
            {
                return Err("send a deadline, a follow-up date or an excitement".into());
            }
            // Check the whole result up front so a bad value is refused here, not at approval.
            tracking::validate_plan(&plan).map_err(e)?;
            let proposal: i64 = sqlx::query_scalar(
                "INSERT INTO proposal(kind, payload) VALUES (?, ?) RETURNING id",
            )
            .bind(crate::KIND_APPLICATION_PLAN)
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
        "propose_profile_change" => {
            use ceevee_profile::repo::{get_basics, Entry, EntryKind};
            use ceevee_profile::Change;
            let now = get_basics(db).await.map_err(e)?;
            let mut changes: Vec<Change> = Vec::new();
            for (field, old) in [
                ("full_name", Some(now.full_name.clone())),
                ("headline", now.headline.clone()),
                ("email", now.email.clone()),
                ("phone", now.phone.clone()),
                ("location", now.location.clone()),
                ("summary", now.summary.clone()),
            ] {
                if let Some(v) = args.get(field).filter(|v| !v.is_null()) {
                    let v = v
                        .as_str()
                        .ok_or_else(|| format!("{field} must be text"))?
                        .trim();
                    if v.is_empty() {
                        return Err(format!("{field} is empty; leave it out to keep it"));
                    }
                    changes.push(Change::SetBasic {
                        field: field.into(),
                        old,
                        new: v.to_owned(),
                    });
                }
            }
            if let Some(list) = args.get("add_skills").filter(|v| !v.is_null()) {
                let list = list
                    .as_array()
                    .ok_or("add_skills must be a list of names")?;
                for n in list {
                    let n = n
                        .as_str()
                        .ok_or("add_skills must be a list of names")?
                        .trim();
                    if !n.is_empty() {
                        changes.push(Change::AddSkill { name: n.to_owned() });
                    }
                }
            }
            for (key, kind) in [
                ("add_experience", EntryKind::Experience),
                ("add_education", EntryKind::Education),
            ] {
                let Some(list) = args.get(key).filter(|v| !v.is_null()) else {
                    continue;
                };
                let list = list
                    .as_array()
                    .ok_or_else(|| format!("{key} must be a list"))?;
                for item in list {
                    let text = |k: &str| {
                        item[k]
                            .as_str()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(str::to_owned)
                    };
                    let title =
                        text("title").ok_or_else(|| format!("each item in {key} needs a title"))?;
                    let bullets = item["bullets"]
                        .as_array()
                        .map(|b| {
                            b.iter()
                                .filter_map(|x| x.as_str())
                                .map(str::to_owned)
                                .collect()
                        })
                        .unwrap_or_default();
                    changes.push(Change::AddEntry {
                        entry: Entry {
                            id: None,
                            kind,
                            title,
                            organization: text("organization"),
                            location: text("location"),
                            start_date: text("start_date"),
                            end_date: text("end_date"),
                            bullets,
                        },
                    });
                }
            }
            if changes.is_empty() {
                return Err(
                    "send at least one thing to change: contact details, skills, a job or a school"
                        .into(),
                );
            }
            let payload = json!({
                "changes": changes, "reason": args["reason"].as_str().unwrap_or_default(), "source": "mcp",
            });
            let proposal: i64 = sqlx::query_scalar(
                "INSERT INTO proposal(kind, payload) VALUES (?, ?) RETURNING id",
            )
            .bind(crate::KIND_PROFILE_CHANGE)
            .bind(payload.to_string())
            .fetch_one(db.pool())
            .await
            .map_err(|x| x.to_string())?;
            Ok(json!({
                "queued": true,
                "proposal_id": proposal,
                "changes": changes.iter().map(ceevee_profile::describe).collect::<Vec<_>>(),
                "note": "Nothing changed yet. The user will see this in CeeVee and can approve or skip it."
            }))
        }
        _ => Err(format!("unknown tool {name}")),
    }
}

/// Carry out an approved `mcp_profile` proposal: each listed change is applied, and one that is
/// already on the profile does nothing.
pub async fn apply_profile_proposal(db: &Db, payload: &Value) -> ceevee_core::Result<()> {
    let changes: Vec<ceevee_profile::Change> = serde_json::from_value(payload["changes"].clone())
        .map_err(|e| {
        ceevee_core::Error::Invalid(format!("proposal has no readable changes: {e}"))
    })?;
    for c in &changes {
        ceevee_profile::repo::apply(db, c).await?;
    }
    Ok(())
}

fn plan_of(a: &tracking::Application) -> tracking::Plan {
    tracking::Plan {
        deadline: a.deadline.clone(),
        follow_up_on: a.follow_up_on.clone(),
        excitement: a.excitement,
    }
}

/// Carry out an approved `mcp_plan` proposal: only the fields the app asked about change.
pub async fn apply_plan_proposal(db: &Db, payload: &Value) -> ceevee_core::Result<()> {
    let id = payload["application_id"]
        .as_i64()
        .ok_or_else(|| ceevee_core::Error::Invalid("proposal has no application".into()))?;
    let app = tracking::get(db, id).await?;
    let mut plan = plan_of(&app);
    if let Some(v) = payload["deadline"].as_str() {
        plan.deadline = Some(v.to_owned()).filter(|v| !v.is_empty());
    }
    if let Some(v) = payload["follow_up_on"].as_str() {
        plan.follow_up_on = Some(v.to_owned()).filter(|v| !v.is_empty());
    }
    if let Some(n) = payload["excitement"].as_i64() {
        plan.excitement = if n == 0 { None } else { Some(n) };
    }
    tracking::set_plan(db, id, &plan).await?;
    Ok(())
}

/// Carry out an approved `mcp_add_application` proposal.
pub async fn apply_add_application_proposal(
    db: &Db,
    payload: &Value,
    now: &str,
) -> ceevee_core::Result<()> {
    let status = Status::parse(payload["status"].as_str().unwrap_or("draft"))?;
    tracking::add_manual(
        db,
        payload["company"].as_str().unwrap_or_default(),
        payload["title"].as_str().unwrap_or_default(),
        status,
        now,
    )
    .await?;
    Ok(())
}

/// Carry out an approved `mcp_title` proposal.
pub async fn apply_title_proposal(db: &Db, payload: &Value) -> ceevee_core::Result<()> {
    let id = payload["application_id"]
        .as_i64()
        .ok_or_else(|| ceevee_core::Error::Invalid("proposal has no application".into()))?;
    tracking::set_title(db, id, payload["title"].as_str().unwrap_or_default().trim()).await
}

/// Carry out an approved `mcp_dismiss_job_type` proposal.
pub async fn apply_dismiss_job_type_proposal(db: &Db, payload: &Value) -> ceevee_core::Result<()> {
    ceevee_search::relevance::dismiss_job_type(db, payload["title"].as_str().unwrap_or_default())
        .await
}

/// Carry out an approved `mcp_dismiss_jobs` proposal.
pub async fn apply_dismiss_jobs_proposal(db: &Db, payload: &Value) -> ceevee_core::Result<()> {
    for id in payload["job_ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_i64)
    {
        postings::set_state(db, id, postings::State::Dismissed).await?;
    }
    Ok(())
}

/// Carry out an approved `mcp_move_to_network` proposal.
pub async fn apply_move_to_network_proposal(db: &Db, payload: &Value) -> ceevee_core::Result<()> {
    let id = payload["application_id"]
        .as_i64()
        .ok_or_else(|| ceevee_core::Error::Invalid("proposal has no application".into()))?;
    ceevee_mail::create::move_to_network(db, id)
        .await
        .map(|_| ())
}

/// Carry out an approved `mcp_keep_found_jobs` proposal: keep every found job still waiting.
pub async fn apply_keep_found_jobs_proposal(db: &Db) -> ceevee_core::Result<u32> {
    ceevee_mail::create::confirm_all(db).await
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
