use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

fn facts() -> Facts {
    Facts {
        version: "1.2.3".into(),
        os: "windows".into(),
        arch: Some("x64".into()),
        license: "trial".into(),
        trial_day: Some(4),
    }
}

/// A one-shot local server that records the first request it gets and answers `status`.
async fn capture(status: &'static str) -> (String, tokio::task::JoinHandle<String>) {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/v1/usage", l.local_addr().unwrap());
    let h = tokio::spawn(async move {
        let (mut s, _) = l.accept().await.unwrap();
        let mut buf = vec![0u8; 16384];
        let n = s.read(&mut buf).await.unwrap();
        let _ = s
            .write_all(format!("HTTP/1.1 {status}\r\ncontent-length: 0\r\n\r\n").as_bytes())
            .await;
        String::from_utf8_lossy(&buf[..n]).to_string()
    });
    (url, h)
}

async fn make(url: &str) -> Analytics {
    let a = Analytics::with_endpoint(ceevee_db::Db::open_in_memory().await.unwrap(), url);
    a.load().await;
    a
}

#[test]
fn catalog_ids_have_the_service_shape_and_every_mapping_is_in_it() {
    let mut seen = std::collections::HashSet::new();
    for id in CATALOG {
        assert!(seen.insert(id), "{id} twice");
        let parts: Vec<&str> = id.split('.').collect();
        assert_eq!(parts[0], "ceevee");
        assert!((2..=6).contains(&parts.len()));
        for p in &parts[1..] {
            assert!(
                !p.is_empty()
                    && p.len() <= 24
                    && p.chars()
                        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_'),
                "{id}"
            );
        }
    }
    for cmd in [
        "run_search",
        "list_jobs",
        "cancel_model_download",
        "export_document_pdf",
        "set_network_goal",
        "open_info_page",
    ] {
        let (id, _) = command_feature(cmd).unwrap();
        assert!(known(id), "{id}");
    }
    for polled in [
        "license_status",
        "ai_status",
        "model_progress",
        "unread_mail_count",
        "pending_approval_count",
        "analytics_status",
        "app_info",
    ] {
        assert!(command_feature(polled).is_none(), "{polled}");
    }
}

#[test]
fn summary_has_counts_reach_and_nothing_personal() {
    let mut s = State {
        first_day: Some("2026-11-27".into()),
        ..State::default()
    };
    s.mark("ceevee.jobs.search", Signal::Used, "2026-12-05");
    s.mark("ceevee.jobs.view", Signal::Opened, "2026-12-05");
    s.mark("ceevee.model.download", Signal::Abandoned, "2026-12-05");
    s.mark("not.in.catalog", Signal::Used, "2026-12-05");
    s.last_used
        .insert("ceevee.mail.sync".into(), "2026-11-20".into());
    s.last_used
        .insert("ceevee.network.tier".into(), "2026-10-01".into());
    let v = summary(&s, &facts(), "2026-12-05");
    assert_eq!(v["app"], "ceevee");
    assert_eq!(
        v["features"],
        json!({"ceevee.jobs.search": {"used": 1}, "ceevee.jobs.view": {"opened": 1}, "ceevee.model.download": {"abandoned": 1}})
    );
    assert_eq!(v["used_7d"], json!(["ceevee.jobs.search"]));
    assert_eq!(
        v["used_30d"],
        json!(["ceevee.jobs.search", "ceevee.mail.sync"])
    );
    assert_eq!(v["install_week"], "2026-W48");
    assert_eq!(v["trial_day"], 4);
    for k in ["client_id", "install_id", "email", "key"] {
        assert!(v.get(k).is_none());
    }
}

#[tokio::test]
async fn sends_once_a_day_with_no_identifier() {
    let (url, h) = capture("202 Accepted").await;
    let a = make(&url).await;
    a.notice_seen().await.unwrap();
    a.command("run_search");
    a.command("license_status");
    a.send_if_due(&facts()).await;
    let req = h.await.unwrap();
    assert!(req.starts_with("POST /v1/usage"));
    let body: Value = serde_json::from_str(req.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(body["features"], json!({"ceevee.jobs.search": {"used": 1}}));
    assert!(body.get("client_id").is_none());
    // Sent today: nothing more until tomorrow, and the counts start again.
    let st = a.snapshot().unwrap();
    assert!(!st.due(&today_utc()));
    assert!(st.counts.is_empty());
    a.send_if_due(&facts()).await; // no server listening any more; must not try
}

#[tokio::test]
async fn always_on_and_the_notice_is_shown_once() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    // Someone who said "No thanks" to the earlier opt-in still sees the new notice once.
    db.set_setting("analytics_consent", "denied").await.unwrap();
    let a = Analytics::with_endpoint(db, "http://127.0.0.1:9/v1/usage");
    a.load().await;
    assert_eq!(a.notice().await, Notice::Unseen);
    a.notice_seen().await.unwrap();
    assert_eq!(a.notice().await, Notice::Seen);
    a.command("run_search");
    assert_eq!(a.snapshot().unwrap().counts["ceevee.jobs.search"].used, 1);
}

#[tokio::test]
async fn nothing_is_sent_before_the_terms_are_accepted() {
    // Nothing listens here: a send attempt would fail and leave the summary due, so check the counts stay.
    let a = make("http://127.0.0.1:9/v1/usage").await;
    a.command("run_search");
    a.send_if_due(&facts()).await;
    assert_eq!(a.snapshot().unwrap().counts["ceevee.jobs.search"].used, 1);
}

#[tokio::test]
async fn offline_keeps_the_counts() {
    let a = make("http://127.0.0.1:9/v1/usage").await;
    a.notice_seen().await.unwrap();
    a.command("run_search");
    a.send_if_due(&facts()).await;
    let st = a.snapshot().unwrap();
    assert!(st.due(&today_utc()));
    assert_eq!(st.counts["ceevee.jobs.search"].used, 1);
}

#[tokio::test]
async fn counts_survive_a_restart() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let a = Analytics::with_endpoint(db.clone(), "http://127.0.0.1:9");
    a.load().await;
    a.command("add_company");
    a.flush().await;
    let b = Analytics::with_endpoint(db, "http://127.0.0.1:9");
    b.load().await;
    assert_eq!(b.snapshot().unwrap().counts["ceevee.companies.add"].used, 1);
}

#[test]
fn only_plain_site_domains_and_known_methods_are_kept() {
    for ok in ["indeed.com", "jobs.example.co.uk", "a-b.io"] {
        assert!(board_domain_ok(ok), "{ok}");
    }
    for bad in [
        "https://indeed.com/jobs?q=x",
        "indeed.com/jobs",
        "Indeed.com",
        "10.0.0.1",
        "indeed.com:8080",
        "me@indeed.com",
        "localhost",
        "a b.com",
        "",
    ] {
        assert!(!board_domain_ok(bad), "{bad}");
    }
    let c = clean_boards(
        r#"{"indeed.com":{"email_alert":2,"sneaky":5,"direct":0},"https://x.com/a":{"direct":1},"dice.com":{"unsupported":1}}"#,
    );
    assert_eq!(
        serde_json::to_value(&c).unwrap(),
        json!({"indeed.com":{"email_alert":2},"dice.com":{"unsupported":1}})
    );
    assert!(clean_boards("not json").is_empty());
}

#[tokio::test]
async fn board_requests_go_out_with_the_summary_and_are_cleared() {
    let (url, h) = capture("202 Accepted").await;
    let a = make(&url).await;
    a.notice_seen().await.unwrap();
    a.db.set_setting(
        BOARDS_KEY,
        r#"{"indeed.com":{"email_alert":2},"evil path/x":{"direct":1}}"#,
    )
    .await
    .unwrap();
    a.send_if_due(&facts()).await;
    let req = h.await.unwrap();
    let body: Value = serde_json::from_str(req.split("\r\n\r\n").nth(1).unwrap()).unwrap();
    assert_eq!(body["boards"], json!({"indeed.com": {"email_alert": 2}}));
    assert_eq!(
        a.db.get_setting(BOARDS_KEY).await.unwrap().as_deref(),
        Some("")
    );
}

#[test]
fn board_commands_are_counted_features() {
    assert_eq!(
        command_feature("add_job_board"),
        Some(("ceevee.boards.add", Signal::Used))
    );
    assert_eq!(
        command_feature("list_job_boards"),
        Some(("ceevee.boards.view", Signal::Opened))
    );
}

#[test]
fn internal_marker_marks_our_machine() {
    let dir = std::env::temp_dir().join(format!("ht-internal-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    assert!(!our_machine_in(&dir));
    std::fs::write(dir.join(INTERNAL_MARKER), b"").unwrap();
    assert!(our_machine_in(&dir));
    std::fs::remove_dir_all(&dir).unwrap();
}

