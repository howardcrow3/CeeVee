use ceevee_db::Db;
use ceevee_search::postings;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::{Mcp, PROPOSAL_KIND};

const TOKEN: &str = "secret";

async fn start() -> (Mcp, Db) {
    let db = Db::open_in_memory().await.unwrap();
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    (Mcp::start_on(l, db.clone(), TOKEN.into()).unwrap(), db)
}

/// Send raw headers and a body; returns (status, body).
async fn post(port: u16, extra: &str, auth: Option<&str>, body: &str) -> (u16, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let a = auth.map_or(String::new(), |t| format!("Authorization: Bearer {t}\r\n"));
    let req = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\n{a}{extra}Content-Length: {}\r\n\r\n{body}",
        body.len()
    );
    s.write_all(req.as_bytes()).await.unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).await.unwrap();
    let status = out.split_whitespace().nth(1).unwrap().parse().unwrap();
    let body = out.split("\r\n\r\n").nth(1).unwrap_or("").to_string();
    (status, body)
}

async fn rpc(port: u16, method: &str, params: Value) -> Value {
    let body = json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params });
    let (st, text) = post(port, "", Some(TOKEN), &body.to_string()).await;
    assert_eq!(st, 200, "{text}");
    serde_json::from_str(&text).unwrap()
}

async fn call(port: u16, tool: &str, args: Value) -> Value {
    let r = rpc(
        port,
        "tools/call",
        json!({ "name": tool, "arguments": args }),
    )
    .await;
    r["result"].clone()
}

#[tokio::test]
async fn refuses_without_the_token_and_from_browsers() {
    let (mcp, _db) = start().await;
    let body = json!({"jsonrpc":"2.0","id":1,"method":"ping"}).to_string();
    assert_eq!(post(mcp.port(), "", None, &body).await.0, 401);
    assert_eq!(post(mcp.port(), "", Some("nope"), &body).await.0, 401);
    let web = "Origin: https://evil.example\r\n";
    assert_eq!(post(mcp.port(), web, Some(TOKEN), &body).await.0, 403);
    assert_eq!(post(mcp.port(), "", Some(TOKEN), &body).await.0, 200);
}

#[tokio::test]
async fn initialize_lists_tools_and_notifications_get_no_reply() {
    let (mcp, _db) = start().await;
    let r = rpc(
        mcp.port(),
        "initialize",
        json!({"protocolVersion":"2025-03-26"}),
    )
    .await;
    assert_eq!(r["result"]["protocolVersion"], "2025-03-26");
    assert_eq!(r["result"]["serverInfo"]["name"], "ceevee");
    let r = rpc(mcp.port(), "tools/list", json!({})).await;
    let names: Vec<&str> = r["result"]["tools"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["name"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"list_jobs") && names.contains(&"propose_application_status"));
    let note = json!({"jsonrpc":"2.0","method":"notifications/initialized"}).to_string();
    assert_eq!(post(mcp.port(), "", Some(TOKEN), &note).await.0, 202);
    let r = rpc(mcp.port(), "nope", json!({})).await;
    assert_eq!(r["error"]["code"], -32601);
}

#[tokio::test]
async fn reads_work_and_a_bad_call_is_a_readable_error() {
    let (mcp, _db) = start().await;
    let r = call(mcp.port(), "list_applications", json!({})).await;
    assert_eq!(r["isError"], false);
    assert_eq!(r["content"][0]["text"], "[]");
    let r = call(mcp.port(), "get_application", json!({"id": 99})).await;
    assert_eq!(r["isError"], true);
    let r = call(mcp.port(), "get_profile", json!({})).await;
    assert_eq!(r["isError"], false);
}

#[tokio::test]
async fn get_profile_returns_the_whole_profile_and_which_documents_use_it() {
    let (mcp, db) = start().await;
    ceevee_profile::repo::set_basics(
        &db,
        &ceevee_profile::Basics {
            full_name: "Maria Lopez".into(),
            headline: Some("Analyst".into()),
            ..Default::default()
        },
    )
    .await
    .unwrap();
    ceevee_profile::repo::add_skill(&db, "SQL").await.unwrap();
    let resume = ceevee_profile::resume_json::profile_resume(&db)
        .await
        .unwrap();
    ceevee_docs::store::create(
        &db,
        ceevee_docs::store::DocKind::BaseResume,
        "Base resume",
        None,
        None,
        &resume.to_string(),
        "test",
    )
    .await
    .unwrap();
    let r = call(mcp.port(), "get_profile", json!({})).await;
    assert_eq!(r["isError"], false, "{r}");
    let v: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(v["profile"]["full_name"], "Maria Lopez");
    assert_eq!(v["profile"]["skills"][0], "SQL");
    let skills = v["used_by"]
        .as_array()
        .unwrap()
        .iter()
        .find(|u| u["section"] == "skills")
        .unwrap();
    assert_eq!(skills["documents"][0]["title"], "Base resume");
}

#[tokio::test]
async fn exports_the_applications_as_csv_and_changes_nothing() {
    use ceevee_search::tracking::{self, Status};
    let (mcp, db) = start().await;
    tracking::add_manual(&db, "Acme", "Analyst", Status::Sent, "2026-12-01T10:00:00Z")
        .await
        .unwrap();
    let r = call(mcp.port(), "export_applications_csv", json!({})).await;
    assert_eq!(r["isError"], false, "{r}");
    let text = r["content"][0]["text"].as_str().unwrap();
    let v: Value = serde_json::from_str(text).unwrap();
    let csv = v["csv"].as_str().unwrap();
    assert!(csv.starts_with("Company,Job Title,Status"), "{csv}");
    assert!(csv.contains("Acme,Analyst,sent"), "{csv}");
    // A read: nothing was queued for approval.
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM proposal")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[tokio::test]
async fn lists_applications_with_a_date_that_is_due() {
    use ceevee_search::tracking::{self, Plan, Status};
    let (mcp, db) = start().await;
    let a = tracking::add_manual(&db, "Acme", "Analyst", Status::Sent, "2026-12-01T10:00:00Z")
        .await
        .unwrap();
    // A follow-up date long past is always due, whatever today is.
    tracking::set_plan(
        &db,
        a.id,
        &Plan {
            follow_up_on: Some("2020-01-01".into()),
            ..Plan::default()
        },
    )
    .await
    .unwrap();
    let r = call(mcp.port(), "list_due_applications", json!({})).await;
    assert_eq!(r["isError"], false, "{r}");
    let v: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(v[0]["application_id"], a.id);
    assert_eq!(v[0]["kind"], "FollowUp");
    let r = call(mcp.port(), "get_application", json!({"id": a.id})).await;
    let v: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(v["application"]["follow_up_on"], "2020-01-01");
    assert_eq!(v["documents"], json!([]));
    ceevee_docs::store::create(
        &db,
        ceevee_docs::DocKind::CoverLetter,
        "Cover letter: Acme",
        Some(a.id),
        None,
        "Dear Acme",
        "drafted",
    )
    .await
    .unwrap();
    let r = call(mcp.port(), "get_application", json!({"id": a.id})).await;
    let v: Value = serde_json::from_str(r["content"][0]["text"].as_str().unwrap()).unwrap();
    assert_eq!(v["documents"][0]["title"], "Cover letter: Acme");
    assert_eq!(v["documents"][0]["kind"], "cover_letter");
    assert!(v["links"].is_array() && v["emails"].is_array());
}

#[tokio::test]
async fn a_status_change_is_only_a_proposal_until_approved() {
    use ceevee_search::tracking::{self, NewApplication, Status};
    let (mcp, db) = start().await;
    let app = tracking::create(&db, &NewApplication::default(), "2026-01-01T00:00:00Z")
        .await
        .unwrap();
    let r = call(
        mcp.port(),
        "propose_application_status",
        json!({"application_id": app.id, "status": "sent", "reason": "I applied"}),
    )
    .await;
    assert_eq!(r["isError"], false, "{r}");
    // Nothing changed yet.
    assert_eq!(
        tracking::get(&db, app.id).await.unwrap().status,
        Status::Draft
    );
    let (kind, payload): (String, String) =
        sqlx::query_as("SELECT kind, payload FROM proposal WHERE state = 'pending'")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(kind, PROPOSAL_KIND);
    // Approving carries it out.
    let payload: Value = serde_json::from_str(&payload).unwrap();
    crate::apply_proposal(&db, &payload, "2026-01-02T00:00:00Z")
        .await
        .unwrap();
    assert_eq!(
        tracking::get(&db, app.id).await.unwrap().status,
        Status::Sent
    );
    // A move the board does not allow is refused up front.
    let r = call(
        mcp.port(),
        "propose_application_status",
        json!({"application_id": app.id, "status": "draft"}),
    )
    .await;
    assert_eq!(r["isError"], true);
}

#[tokio::test]
async fn off_policy_blocks_proposals() {
    use ceevee_search::tracking::{self, NewApplication};
    let (mcp, db) = start().await;
    let app = tracking::create(&db, &NewApplication::default(), "2026-01-01T00:00:00Z")
        .await
        .unwrap();
    sqlx::query("INSERT INTO policy(category_id, action_modes) VALUES (NULL, ?)")
        .bind(r#"{"application.status":"off"}"#)
        .execute(db.pool())
        .await
        .unwrap();
    let r = call(
        mcp.port(),
        "propose_application_status",
        json!({"application_id": app.id, "status": "sent"}),
    )
    .await;
    assert_eq!(r["isError"], true);
}

/// Every app command must either map to an MCP tool or carry a written reason why not. This is
/// how the MCP server stays current as features are added: adding a command fails this test
/// until `coverage.json` says what to do about it. See docs/MCP.md.
#[test]
fn every_app_command_has_a_tool_or_a_reason() {
    use std::collections::BTreeSet;
    let lib = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../apps/desktop/src-tauri/src/lib.rs"
    );
    let src = std::fs::read_to_string(lib).unwrap();
    let block = src
        .split("collect_commands![")
        .nth(1)
        .and_then(|s| s.split(']').next())
        .expect("the command list in lib.rs");
    let commands: BTreeSet<String> = block
        .split(',')
        .map(|c| c.split_whitespace().collect::<String>())
        .filter(|c| !c.is_empty())
        .collect();
    let manifest: Value =
        serde_json::from_str(include_str!("../coverage.json")).expect("coverage.json parses");
    let manifest = manifest.as_object().unwrap();
    let tools: BTreeSet<String> = crate::tools::list()
        .iter()
        .map(|t| t["name"].as_str().unwrap().to_string())
        .collect();

    let missing: Vec<_> = commands
        .iter()
        .filter(|c| !manifest.contains_key(*c))
        .collect();
    assert!(
        missing.is_empty(),
        "new app commands with no MCP decision: {missing:?}. Add each to crates/ceevee-mcp/coverage.json \
         as {{\"tool\": \"<name>\"}} (and build the tool) or {{\"exempt\": \"<why not>\"}}."
    );
    let stale: Vec<_> = manifest.keys().filter(|k| !commands.contains(*k)).collect();
    assert!(
        stale.is_empty(),
        "coverage.json lists commands that no longer exist: {stale:?}"
    );
    for (cmd, v) in manifest {
        match (
            v.get("tool").and_then(Value::as_str),
            v.get("exempt").and_then(Value::as_str),
        ) {
            (Some(t), None) => assert!(tools.contains(t), "{cmd} maps to unknown tool {t}"),
            (None, Some(why)) => assert!(why.len() >= 15, "{cmd}: give a real reason"),
            _ => panic!("{cmd}: use exactly one of \"tool\" or \"exempt\""),
        }
    }
}

#[tokio::test]
async fn new_reads_work_and_job_and_search_requests_only_queue() {
    let (mcp, db) = start().await;
    for t in [
        "list_documents",
        "list_job_types",
        "suggest_job_types",
        "list_job_site_connectors",
    ] {
        let r = call(mcp.port(), t, json!({})).await;
        assert_eq!(r["isError"], false, "{t}: {r}");
    }
    // The open remote-job feeds are listed beside the connectors, on by default.
    let sites = call(mcp.port(), "list_job_site_connectors", json!({})).await;
    let text = sites["content"][0]["text"].as_str().unwrap_or_default();
    for name in ["Remote OK", "We Work Remotely", "Himalayas", "USAJOBS"] {
        assert!(text.contains(name), "{name} missing: {text}");
    }
    assert_eq!(
        call(mcp.port(), "get_document", json!({"id": 5})).await["isError"],
        true
    );

    let r = call(
        mcp.port(),
        "propose_add_job",
        json!({"url": "https://example.com/jobs/1"}),
    )
    .await;
    assert_eq!(r["isError"], false, "{r}");
    // Asking twice does not stack up duplicates.
    call(
        mcp.port(),
        "propose_add_job",
        json!({"url": "https://example.com/jobs/1"}),
    )
    .await;
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM proposal WHERE kind = ?")
        .bind(crate::KIND_ADD_JOB)
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(n, 1);
    // Nothing was fetched or stored as a job.
    let jobs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM posting")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(jobs, 0);
    // A link that is not a web address is refused.
    let r = call(
        mcp.port(),
        "propose_add_job",
        json!({"url": "file:///etc/passwd"}),
    )
    .await;
    assert_eq!(r["isError"], true);

    // A list of jobs is validated, then waits for approval; nothing is added or fetched.
    let csv =
        "Company,Job Title,Link\nAcme,Analyst,https://x.test/1\nGlobex,Planner,https://x.test/2\n";
    let r = call(mcp.port(), "propose_import_jobs", json!({ "csv": csv })).await;
    assert_eq!(r["isError"], false, "{r}");
    call(mcp.port(), "propose_import_jobs", json!({ "csv": csv })).await;
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM proposal WHERE kind = ?")
        .bind(crate::KIND_IMPORT_JOBS)
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(n, 1);
    let jobs: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM posting")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(jobs, 0);
    for bad in ["", "Name,Email\nAda,a@x.test\n"] {
        let r = call(mcp.port(), "propose_import_jobs", json!({ "csv": bad })).await;
        assert_eq!(r["isError"], true, "{bad}");
    }

    call(mcp.port(), "propose_run_search", json!({})).await;
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM proposal WHERE kind = ?")
        .bind(crate::KIND_RUN_SEARCH)
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(n, 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn stdio_passes_messages_through_and_explains_when_closed() {
    use crate::stdio::{self, Connection};
    let (mcp, _db) = start().await;
    let dir = std::env::temp_dir().join(format!("ceevee-mcp-test-{}", mcp.port()));
    let file = dir.join("connection.json");
    let port = mcp.port();
    let f = file.clone();
    let input = concat!(
        r#"{"jsonrpc":"2.0","id":1,"method":"ping"}"#,
        "\n",
        r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#,
        "\n",
        r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#,
        "\n",
    );
    // Not running yet: a request gets a readable error, a notification gets nothing.
    let g = file.clone();
    let closed = tokio::task::spawn_blocking(move || {
        let mut out = Vec::new();
        stdio::run(&g, input.as_bytes(), &mut out);
        String::from_utf8(out).unwrap()
    })
    .await
    .unwrap();
    assert_eq!(closed.lines().count(), 2, "{closed}");
    assert!(closed.contains("not running"), "{closed}");
    stdio::write_connection(
        &file,
        &Connection {
            port,
            token: TOKEN.into(),
        },
    )
    .unwrap();
    let out = tokio::task::spawn_blocking(move || {
        let mut out = Vec::new();
        stdio::run(&f, input.as_bytes(), &mut out);
        String::from_utf8(out).unwrap()
    })
    .await
    .unwrap();
    let lines: Vec<Value> = out
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect();
    assert_eq!(lines.len(), 2, "{out}");
    assert_eq!(lines[0]["id"], 1);
    assert!(lines[1]["result"]["tools"].as_array().unwrap().len() > 5);

    // A wrong secret is reported, not silently ignored.
    stdio::write_connection(
        &file,
        &Connection {
            port,
            token: "wrong".into(),
        },
    )
    .unwrap();
    let f = file.clone();
    let out = tokio::task::spawn_blocking(move || {
        let mut out = Vec::new();
        stdio::run(&f, input.as_bytes(), &mut out);
        String::from_utf8(out).unwrap()
    })
    .await
    .unwrap();
    assert!(out.contains("secret changed"), "{out}");
    stdio::remove_connection(&file);
    assert!(!file.exists());
}

#[tokio::test]
async fn a_plan_change_is_only_a_proposal_until_approved() {
    use ceevee_search::tracking::{self, Plan, Status};
    let (mcp, db) = start().await;
    let app = tracking::add_manual(
        &db,
        "Acme",
        "Analyst",
        Status::Draft,
        "2026-12-01T10:00:00Z",
    )
    .await
    .unwrap();
    tracking::set_plan(
        &db,
        app.id,
        &Plan {
            deadline: Some("2026-12-20".into()),
            follow_up_on: None,
            excitement: Some(2),
        },
    )
    .await
    .unwrap();
    let r = call(
        mcp.port(),
        "propose_application_plan",
        json!({"application_id": app.id, "follow_up_on": "2026-12-15", "excitement": 5}),
    )
    .await;
    assert_eq!(r["isError"], false, "{r}");
    // Nothing changed yet.
    let now = tracking::get(&db, app.id).await.unwrap();
    assert_eq!((now.follow_up_on, now.excitement), (None, Some(2)));
    let (kind, payload): (String, String) =
        sqlx::query_as("SELECT kind, payload FROM proposal WHERE state = 'pending'")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(kind, crate::KIND_APPLICATION_PLAN);
    crate::apply_plan_proposal(&db, &serde_json::from_str(&payload).unwrap())
        .await
        .unwrap();
    let now = tracking::get(&db, app.id).await.unwrap();
    // Sent fields changed; the deadline that was not sent stays.
    assert_eq!(now.follow_up_on.as_deref(), Some("2026-12-15"));
    assert_eq!(now.excitement, Some(5));
    assert_eq!(now.deadline.as_deref(), Some("2026-12-20"));
}

#[tokio::test]
async fn a_bad_plan_proposal_is_refused_up_front() {
    use ceevee_search::tracking::{self, Status};
    let (mcp, db) = start().await;
    let app = tracking::add_manual(
        &db,
        "Acme",
        "Analyst",
        Status::Draft,
        "2026-12-01T10:00:00Z",
    )
    .await
    .unwrap();
    for args in [
        json!({"application_id": app.id}),
        json!({"application_id": app.id, "deadline": "soon"}),
        json!({"application_id": app.id, "excitement": 9}),
        json!({"application_id": 999, "excitement": 3}),
    ] {
        let r = call(mcp.port(), "propose_application_plan", args).await;
        assert_eq!(r["isError"], true, "{r}");
    }
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM proposal")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[tokio::test]
async fn outside_apps_can_ask_how_a_job_site_would_be_followed_and_nothing_changes() {
    let (mcp, db) = start().await;
    let r = call(
        mcp.port(),
        "plan_job_board",
        json!({"site": "https://www.indeed.com/jobs?q=nurse"}),
    )
    .await;
    let text = r["content"][0]["text"].as_str().unwrap();
    let v: Value = serde_json::from_str(text).unwrap();
    assert_eq!(v["method"], "email_alert");
    assert_eq!(v["name"], "Indeed");
    // Asking is read-only: nothing is followed and nothing is counted.
    let l = call(mcp.port(), "list_job_boards", json!({})).await;
    assert_eq!(l["content"][0]["text"].as_str().unwrap().trim(), "[]");
    assert_eq!(db.get_setting("usage.boards").await.unwrap(), None);
}

#[tokio::test(flavor = "multi_thread")]
async fn watching_a_company_is_only_a_proposal() {
    let (mcp, db) = start().await;
    let r = call(
        mcp.port(),
        "propose_watch_company",
        json!({"name": "Salesforce", "careers_link": "https://www.salesforce.com/company/careers/"}),
    )
    .await;
    assert_ne!(r["isError"], true);
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM proposal WHERE kind = ?")
        .bind(crate::KIND_WATCH_COMPANY)
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(n, 1);
    // Nothing is watched until the person approves.
    let w: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM company")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(w, 0);
    let bad = call(mcp.port(), "propose_watch_company", json!({"name": " "})).await;
    assert_eq!(bad["isError"], true);
    let bad = call(
        mcp.port(),
        "propose_watch_company",
        json!({"name": "X", "careers_link": "file:///etc/passwd"}),
    )
    .await;
    assert_eq!(bad["isError"], true);
}

#[tokio::test]
async fn a_profile_change_is_only_a_proposal_until_approved() {
    let (mcp, db) = start().await;
    let r = call(
        mcp.port(),
        "propose_profile_change",
        json!({
            "phone": "614-555-0100",
            "add_skills": ["SQL", "Python"],
            "add_experience": [{"title": "Senior Analyst", "organization": "Northfield", "start_date": "2021-03", "bullets": ["Built dashboards"]}],
            "reason": "From the resume you shared"
        }),
    )
    .await;
    assert_eq!(r["isError"], false, "{r}");
    // Nothing changed yet.
    assert_eq!(
        ceevee_profile::repo::get_basics(&db).await.unwrap().phone,
        None
    );
    assert!(ceevee_profile::repo::list_skills(&db)
        .await
        .unwrap()
        .is_empty());
    let (kind, payload): (String, String) =
        sqlx::query_as("SELECT kind, payload FROM proposal WHERE state = 'pending'")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(kind, crate::KIND_PROFILE_CHANGE);
    let payload: Value = serde_json::from_str(&payload).unwrap();
    crate::apply_profile_proposal(&db, &payload).await.unwrap();
    // Approving twice adds nothing twice.
    crate::apply_profile_proposal(&db, &payload).await.unwrap();
    assert_eq!(
        ceevee_profile::repo::get_basics(&db)
            .await
            .unwrap()
            .phone
            .as_deref(),
        Some("614-555-0100")
    );
    assert_eq!(
        ceevee_profile::repo::list_skills(&db).await.unwrap(),
        ["SQL", "Python"]
    );
    let jobs = ceevee_profile::repo::list_entries(&db, ceevee_profile::repo::EntryKind::Experience)
        .await
        .unwrap();
    assert_eq!(jobs.len(), 1);
    assert_eq!(jobs[0].bullets, ["Built dashboards"]);
}

#[tokio::test]
async fn an_empty_or_bad_profile_proposal_is_refused() {
    let (mcp, db) = start().await;
    for args in [
        json!({}),
        json!({"phone": ""}),
        json!({"add_experience": [{"organization": "X"}]}),
        json!({"add_skills": "SQL"}),
    ] {
        let r = call(mcp.port(), "propose_profile_change", args.clone()).await;
        assert_eq!(r["isError"], true, "{args}: {r}");
    }
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM proposal")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[tokio::test]
async fn application_job_and_people_requests_only_queue_until_applied() {
    use ceevee_search::tracking::{self, Status};
    let (mcp, db) = start().await;
    let port = mcp.port();

    assert_eq!(call(port, "list_people", json!({})).await["isError"], false);

    let r = call(
        port,
        "propose_add_application",
        json!({"company": "Acme", "title": "Designer", "status": "sent"}),
    )
    .await;
    assert_eq!(r["isError"], false, "{r}");
    assert!(tracking::list(&db, &tracking::Filter::default())
        .await
        .unwrap()
        .is_empty());
    let payload = pending_payload(&db, crate::KIND_ADD_APPLICATION).await;
    crate::apply_add_application_proposal(&db, &payload, "2026-01-01T00:00:00Z")
        .await
        .unwrap();
    let apps = tracking::list(&db, &tracking::Filter::default())
        .await
        .unwrap();
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].status, Status::Sent);

    let id = apps[0].id;
    let r = call(
        port,
        "propose_application_title",
        json!({"application_id": id, "title": "Senior Designer"}),
    )
    .await;
    assert_eq!(r["isError"], false, "{r}");
    let payload = pending_payload(&db, crate::KIND_APPLICATION_TITLE).await;
    crate::apply_title_proposal(&db, &payload).await.unwrap();

    // Bad input is refused up front.
    for (tool, args) in [
        ("propose_dismiss_jobs", json!({"job_ids": []})),
        (
            "propose_add_application",
            json!({"company": "", "title": "x"}),
        ),
        (
            "propose_application_title",
            json!({"application_id": 999, "title": "x"}),
        ),
    ] {
        assert_eq!(call(port, tool, args).await["isError"], true, "{tool}");
    }
    let r = call(port, "propose_dismiss_jobs", json!({"job_ids": [1, 2]})).await;
    assert_eq!(r["isError"], false, "{r}");
}

#[tokio::test]
async fn keep_all_found_jobs_is_only_a_proposal_until_approved() {
    let (mcp, db) = start().await;
    let port = mcp.port();
    let r = call(
        port,
        "propose_keep_all_found_jobs",
        json!({"reason": "They are all mine"}),
    )
    .await;
    assert_eq!(r["isError"], false, "{r}");
    // Asking again does not stack a second request.
    call(port, "propose_keep_all_found_jobs", json!({})).await;
    let n: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM proposal WHERE kind = ? AND state = 'pending'")
            .bind(crate::KIND_KEEP_FOUND_JOBS)
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(n, 1);
    // Nothing waits in the mail, so approving keeps nothing and does not fail.
    assert_eq!(crate::apply_keep_found_jobs_proposal(&db).await.unwrap(), 0);
}

async fn pending_payload(db: &Db, kind: &str) -> Value {
    let text: String =
        sqlx::query_scalar("SELECT payload FROM proposal WHERE kind = ? AND state = 'pending'")
            .bind(kind)
            .fetch_one(db.pool())
            .await
            .unwrap();
    serde_json::from_str(&text).unwrap()
}

#[tokio::test]
async fn dismissing_a_job_type_is_only_a_proposal_until_approved() {
    let (mcp, db) = start().await;
    let r = call(
        mcp.port(),
        "propose_dismiss_job_type",
        json!({"title": "Contact Us"}),
    )
    .await;
    assert_eq!(r["isError"], false, "{r}");
    let n: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM proposal WHERE kind = 'mcp_dismiss_job_type'")
            .fetch_one(db.pool())
            .await
            .unwrap();
    assert_eq!(n, 1);
    let r = call(
        mcp.port(),
        "propose_dismiss_job_type",
        json!({"title": " "}),
    )
    .await;
    assert_eq!(r["isError"], true);
}

#[tokio::test]
async fn moving_an_entry_to_network_is_only_a_proposal_until_approved() {
    let (mcp, db) = start().await;
    let r = call(
        mcp.port(),
        "propose_move_to_network",
        json!({"application_id": 999}),
    )
    .await;
    assert_eq!(r["isError"], true, "an unknown application is refused");
    let r = call(mcp.port(), "propose_move_to_network", json!({})).await;
    assert_eq!(r["isError"], true);
    let n: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM proposal WHERE kind = ?")
        .bind(crate::KIND_MOVE_TO_NETWORK)
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(n, 0);
}

#[tokio::test]
async fn the_batch_is_listed_without_the_answers() {
    let db = Db::open_in_memory().await.unwrap();
    let p = postings::NewPosting {
        source: "greenhouse".into(),
        url: "https://boards.greenhouse.io/acme/jobs/7".into(),
        company: "Acme".into(),
        title: "Analyst".into(),
        location: None,
        level: None,
        pay: None,
        body: None,
    };
    let now = "2026-12-01T09:00:00Z";
    let postings::Ingest::New(id) = postings::ingest(&db, &p, now).await.unwrap() else {
        panic!("not new")
    };
    let q = json!([
        {"label": "Race", "required": true, "answer": "Private"},
        {"label": "Why us?", "required": true, "answer": " "}
    ]);
    sqlx::query("INSERT INTO batch_item (posting_id, state, questions, added_at) VALUES (?, 'review', ?, ?)")
        .bind(id)
        .bind(q.to_string())
        .bind(now)
        .execute(db.pool())
        .await
        .unwrap();
    let v = crate::tools::call(&db, "list_batch", &json!({}))
        .await
        .unwrap();
    assert_eq!(v[0]["company"], "Acme");
    assert_eq!(v[0]["questions_to_answer"], 1);
    assert!(!v.to_string().contains("Private"));
}

#[tokio::test]
async fn the_interview_guide_is_read_without_anything_from_emails() {
    use ceevee_search::tracking::{add_manual, Status};
    let db = Db::open_in_memory().await.unwrap();
    let app = add_manual(
        &db,
        "Acme",
        "Analyst",
        Status::Interview,
        "2027-01-05T09:00:00Z",
    )
    .await
    .unwrap();
    let args = json!({ "application_id": app.id });
    let get = || crate::tools::call(&db, "get_interview_guide", &args);
    assert_eq!(get().await.unwrap()["guide"], Value::Null);
    let content = json!({
        "questions": [{ "question": "Why us?", "why": "", "fact": null }],
        "steps": [{ "name": "Panel", "source": "email", "quote": "secret words" }],
        "format": "Video call",
        "about": { "summary": "Acme makes maps.", "facts": [], "site": "https://acme.test/" },
        "news": { "items": [{ "story": { "headline": "Acme maps the moon", "sources": [{ "url": "https://n.test/1" }] }, "say": "Ask who maps it." }] },
        "asks": [
            { "person": "Dana Reed", "question": "From an email?", "why": "" },
            { "person": "Luis Ortega", "question": "Added by hand?", "why": "" },
            { "person": "", "question": "For anyone?", "why": "" }
        ]
    });
    sqlx::query(
        "INSERT INTO interview_guide (application_id, content, inputs, made_at) VALUES (?, ?, '{}', '')",
    )
    .bind(app.id)
    .bind(content.to_string())
    .execute(db.pool())
    .await
    .unwrap();
    for (name, removed, from_email) in [
        ("Dana Reed", 0, 1),
        ("Luis Ortega", 0, 0),
        ("Sam Lee", 1, 0),
    ] {
        sqlx::query("INSERT INTO interviewer (application_id, name, removed, from_email) VALUES (?, ?, ?, ?)")
            .bind(app.id)
            .bind(name)
            .bind(removed)
            .bind(from_email)
            .execute(db.pool())
            .await
            .unwrap();
    }
    ceevee_docs::practice::keep_answer(&db, app.id, "Why us?", "Maps.", None)
        .await
        .unwrap();
    let v = get().await.unwrap();
    assert_eq!(
        v["interviewers"],
        json!([{ "name": "Luis Ortega", "role": "" }])
    );
    assert_eq!(v["guide"]["questions"][0]["question"], "Why us?");
    assert_eq!(v["guide"]["about"]["summary"], "Acme makes maps.");
    assert_eq!(v["guide"]["news"]["items"][0]["say"], "Ask who maps it.");
    assert_eq!(v["guide"]["asks"].as_array().unwrap().len(), 2);
    for word in ["secret words", "Panel", "Video call", "Dana", "Sam"] {
        assert!(!v.to_string().contains(word), "{word}");
    }
    assert_eq!(v["answers"][0]["answer"], "Maps.");
}
