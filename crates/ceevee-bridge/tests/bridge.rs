use std::sync::{Arc, Mutex};

use ceevee_apply::engine::Answers;
use ceevee_bridge::protocol::CaptureReply;
use ceevee_bridge::{Backend, Bridge, Prepared};
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

struct Started {
    bridge: Bridge,
    saved: Arc<Mutex<Vec<Vec<String>>>>,
}

async fn start_with(tokens: Vec<String>) -> Started {
    let saved: Arc<Mutex<Vec<Vec<String>>>> = Arc::default();
    let s = saved.clone();
    let backend = Backend {
        answers: Box::new(|url| {
            Box::pin(async move {
                let saved = url.ends_with("/jobs/12");
                let mut answers = Answers::from_parts(
                    "Ada Lovelace",
                    Some("ada@example.com"),
                    None,
                    None,
                    &[],
                    &[],
                );
                answers.resume_pdf = Some("resume.pdf".into());
                answers.cover_letter_pdf = saved.then(|| "letter.pdf".into());
                Ok(Prepared {
                    answers,
                    job: saved.then_some(12),
                    note: saved.then(|| "the resume mentions 40%".into()),
                })
            })
        }),
        document: Box::new(|kind, job| {
            Box::pin(async move {
                Ok(match (kind.as_str(), job) {
                    ("resume", None) => Some(("resume.pdf".to_string(), b"%PDF-1".to_vec())),
                    (_, Some(12)) => Some((format!("{kind}-12.pdf"), b"%PDF-1".to_vec())),
                    _ => None,
                })
            })
        }),
        capture: Box::new(|r| {
            Box::pin(async move {
                Ok(CaptureReply {
                    new: u32::try_from(r.jobs.len()).unwrap(),
                    shown: r.show,
                    ..CaptureReply::default()
                })
            })
        }),
        tokens_changed: Box::new(move |t| s.lock().unwrap().push(t)),
    };
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let bridge = Bridge::start_on(listener, backend, tokens).unwrap();
    Started { bridge, saved }
}

async fn start() -> Started {
    start_with(Vec::new()).await
}

/// Send one request and return the status and the JSON body.
async fn call(
    port: u16,
    method: &str,
    path: &str,
    host: Option<&str>,
    extra: &[(&str, &str)],
    body: &str,
) -> (u16, Value) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let host = host.map_or(format!("127.0.0.1:{port}"), str::to_string);
    let mut req = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\n");
    for (k, v) in extra {
        req.push_str(&format!("{k}: {v}\r\n"));
    }
    req.push_str(&format!("Content-Length: {}\r\n\r\n{body}", body.len()));
    s.write_all(req.as_bytes()).await.unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).await.unwrap();
    let status = out.split_whitespace().nth(1).unwrap().parse().unwrap();
    let body = out.split("\r\n\r\n").nth(1).unwrap_or("");
    (status, serde_json::from_str(body).unwrap_or(Value::Null))
}

const EXT: (&str, &str) = ("Origin", "chrome-extension://abcdef");

/// Pair a browser the way the extension does and return its token.
async fn pair(st: &Started) -> String {
    let port = st.bridge.port();
    let (_, v) = call(
        port,
        "POST",
        "/pair",
        None,
        &[EXT],
        r#"{"browser":"Chrome"}"#,
    )
    .await;
    let id = v["id"].as_str().unwrap().to_string();
    let (_, v) = call(port, "GET", &format!("/pair/{id}"), None, &[EXT], "").await;
    assert_eq!(v["state"], "pending");
    let pending = st.bridge.pending().unwrap();
    assert_eq!(
        (pending.id.as_str(), pending.browser.as_str()),
        (id.as_str(), "Chrome")
    );
    assert!(st.bridge.approve(&id));
    let (_, v) = call(port, "GET", &format!("/pair/{id}"), None, &[EXT], "").await;
    assert_eq!(v["state"], "approved");
    v["token"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn ping_answers_only_this_computer_and_only_extensions() {
    let st = start().await;
    let port = st.bridge.port();
    let (code, v) = call(port, "GET", "/ping", None, &[], "").await;
    assert_eq!((code, v["app"].as_str()), (200, Some("CeeVee")));
    // A web page's origin is refused, and so is a name that is not this computer.
    let (code, _) = call(
        port,
        "GET",
        "/ping",
        None,
        &[("Origin", "https://evil.example")],
        "",
    )
    .await;
    assert_eq!(code, 403);
    let (code, _) = call(port, "GET", "/ping", Some("evil.example"), &[], "").await;
    assert_eq!(code, 403);
    let (code, _) = call(
        port,
        "GET",
        "/ping",
        Some(&format!("localhost:{port}")),
        &[EXT],
        "",
    )
    .await;
    assert_eq!(code, 200);
    let (code, _) = call(port, "GET", "/nothing", None, &[], "").await;
    assert_eq!(code, 404);
}

#[tokio::test]
async fn nothing_works_without_an_approved_token() {
    let st = start().await;
    let port = st.bridge.port();
    for (m, p) in [
        ("POST", "/plan"),
        ("POST", "/capture"),
        ("GET", "/document/resume"),
        ("GET", "/document/resume/12"),
    ] {
        let (code, _) = call(port, m, p, None, &[EXT], "{}").await;
        assert_eq!(code, 401, "{p}");
        let (code, _) = call(
            port,
            m,
            p,
            None,
            &[EXT, ("Authorization", "Bearer guess")],
            "{}",
        )
        .await;
        assert_eq!(code, 401, "{p}");
    }
}

#[tokio::test]
async fn pairing_gives_a_token_once_and_it_is_remembered() {
    let st = start().await;
    let token = pair(&st).await;
    assert_eq!(token.len(), 64);
    assert_eq!(st.bridge.connected(), 1);
    assert_eq!(
        st.saved.lock().unwrap().last().unwrap(),
        &vec![token.clone()]
    );
    // The token is handed over once.
    let port = st.bridge.port();
    let (code, _) = call(port, "GET", "/pair/ffff", None, &[EXT], "").await;
    assert_eq!(code, 404);
    // And it works, including after a restart that is given the saved token.
    let again = start_with(vec![token.clone()]).await;
    let auth = format!("Bearer {token}");
    let (code, _) = call(
        again.bridge.port(),
        "GET",
        "/document/resume",
        None,
        &[EXT, ("Authorization", &auth)],
        "",
    )
    .await;
    assert_eq!(code, 200);
}

#[tokio::test]
async fn denying_gives_no_token() {
    let st = start().await;
    let port = st.bridge.port();
    let (_, v) = call(port, "POST", "/pair", None, &[EXT], r#"{"browser":"Edge"}"#).await;
    let id = v["id"].as_str().unwrap();
    assert!(st.bridge.deny(id));
    let (_, v) = call(port, "GET", &format!("/pair/{id}"), None, &[EXT], "").await;
    assert_eq!(v["state"], "denied");
    assert!(v["token"].is_null());
    assert_eq!(st.bridge.connected(), 0);
    assert!(!st.bridge.approve(id));
}

#[tokio::test]
async fn a_plan_fills_known_fields_and_flags_the_rest() {
    let st = start().await;
    let token = pair(&st).await;
    let auth = format!("Bearer {token}");
    let body = json!({
        "url": "https://boards.greenhouse.io/acme/jobs/1",
        "page_text": "Apply for this job",
        "fields": [
            {"id": "a", "label": "Email", "kind": "text", "required": true},
            {"id": "b", "label": "Are you authorized to work in the US?", "kind": "text", "required": true},
            {"id": "c", "label": "Favourite colour", "kind": "text", "required": false}
        ]
    })
    .to_string();
    let (code, v) = call(
        st.bridge.port(),
        "POST",
        "/plan",
        None,
        &[EXT, ("Authorization", &auth)],
        &body,
    )
    .await;
    assert_eq!(code, 200);
    assert_eq!(
        v["steps"],
        json!([{"field_id": "a", "action": "fill", "value": "ada@example.com"}])
    );
    assert_eq!(v["ready_to_submit"], false);
    let states: Vec<(&str, &str)> = v["checklist"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| (i["label"].as_str().unwrap(), i["state"].as_str().unwrap()))
        .collect();
    assert_eq!(
        states,
        vec![
            ("Are you authorized to work in the US?", "needs_you"),
            ("Favourite colour", "left_blank"),
            ("Email", "filled"),
        ]
    );
}

#[tokio::test]
async fn pages_that_are_never_automated_get_no_answers() {
    let st = start().await;
    let token = pair(&st).await;
    let auth = format!("Bearer {token}");
    let body = json!({
        "url": "https://www.linkedin.com/jobs/view/1/apply/",
        "fields": [{"id": "a", "label": "Email", "kind": "text", "required": true}]
    })
    .to_string();
    let (_, v) = call(
        st.bridge.port(),
        "POST",
        "/plan",
        None,
        &[EXT, ("Authorization", &auth)],
        &body,
    )
    .await;
    assert!(v["refused"].as_str().unwrap().contains("LinkedIn"));
    assert_eq!(v["steps"], json!([]));
}

#[tokio::test]
async fn documents_come_as_base64_and_a_missing_one_is_404() {
    let st = start().await;
    let token = pair(&st).await;
    let auth = format!("Bearer {token}");
    let h = [EXT, ("Authorization", auth.as_str())];
    let (code, v) = call(st.bridge.port(), "GET", "/document/resume", None, &h, "").await;
    assert_eq!(
        (code, v["file_name"].as_str(), v["data_base64"].as_str()),
        (200, Some("resume.pdf"), Some("JVBERi0x"))
    );
    let (code, _) = call(
        st.bridge.port(),
        "GET",
        "/document/cover_letter",
        None,
        &h,
        "",
    )
    .await;
    assert_eq!(code, 404);
}

#[tokio::test]
async fn disconnecting_revokes_every_token_and_big_bodies_are_refused() {
    let st = start().await;
    let token = pair(&st).await;
    let auth = format!("Bearer {token}");
    st.bridge.disconnect_all();
    assert_eq!(st.bridge.connected(), 0);
    assert!(st.saved.lock().unwrap().last().unwrap().is_empty());
    let port = st.bridge.port();
    let (code, _) = call(
        port,
        "GET",
        "/document/resume",
        None,
        &[EXT, ("Authorization", &auth)],
        "",
    )
    .await;
    assert_eq!(code, 401);
    let mut s = TcpStream::connect(("127.0.0.1", port)).await.unwrap();
    let req =
        format!("POST /plan HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nContent-Length: 5000000\r\n\r\n");
    s.write_all(req.as_bytes()).await.unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).await.unwrap();
    assert!(out.starts_with("HTTP/1.1 413"));
}

#[tokio::test]
async fn a_paired_extension_can_send_job_listings() {
    let st = start().await;
    let token = pair(&st).await;
    let auth = format!("Bearer {token}");
    let body = r#"{"jobs":[{"title":"Nurse","company":"Mercy","url":"https://www.indeed.com/viewjob?jk=a1b2c3d4e5f60718"}]}"#;
    let (code, v) = call(
        st.bridge.port(),
        "POST",
        "/capture",
        None,
        &[EXT, ("Authorization", &auth)],
        body,
    )
    .await;
    assert_eq!(code, 200);
    assert_eq!(
        v,
        json!({"new": 1, "duplicates": 0, "blocked": 0, "shown": false})
    );
    // The app comes forward only when the person asked to see the jobs.
    let show = body.replacen('{', r#"{"show": true, "#, 1);
    let (code, v) = call(
        st.bridge.port(),
        "POST",
        "/capture",
        None,
        &[EXT, ("Authorization", &auth)],
        &show,
    )
    .await;
    assert_eq!((code, &v["shown"]), (200, &json!(true)));
    let (code, _) = call(
        st.bridge.port(),
        "POST",
        "/capture",
        None,
        &[EXT, ("Authorization", &auth)],
        "nope",
    )
    .await;
    assert_eq!(code, 400);
}

#[tokio::test]
async fn last_seen_is_set_only_by_a_paired_browser() {
    let st = start().await;
    let port = st.bridge.port();
    assert_eq!(st.bridge.last_seen_secs(), None);
    // A bad token does not count as the browser checking in.
    let (code, _) = call(
        port,
        "GET",
        "/document/resume",
        None,
        &[EXT, ("Authorization", "Bearer nope")],
        "",
    )
    .await;
    assert_eq!(code, 401);
    assert_eq!(st.bridge.last_seen_secs(), None);
    let token = pair(&st).await;
    assert_eq!(st.bridge.last_seen_secs(), None);
    let auth = format!("Bearer {token}");
    call(
        port,
        "GET",
        "/document/resume",
        None,
        &[EXT, ("Authorization", auth.as_str())],
        "",
    )
    .await;
    assert!(st.bridge.last_seen_secs().is_some_and(|s| s < 5));
}

#[tokio::test]
async fn a_saved_job_gets_the_documents_made_for_it() {
    let st = start().await;
    let token = pair(&st).await;
    let auth = format!("Bearer {token}");
    let h = [EXT, ("Authorization", auth.as_str())];
    let port = st.bridge.port();
    let plan = |job: u32| {
        json!({
            "url": format!("https://boards.greenhouse.io/acme/jobs/{job}"),
            "fields": [
                {"id": "r", "label": "Resume", "kind": "file", "required": true},
                {"id": "c", "label": "Cover letter", "kind": "file", "required": false}
            ]
        })
        .to_string()
    };
    let (_, v) = call(port, "POST", "/plan", None, &h, &plan(12)).await;
    assert_eq!(v["steps"][0]["value"], "resume/12");
    assert_eq!(v["steps"][1]["value"], "cover_letter/12");
    assert_eq!(v["checklist"][0]["state"], "check_this");
    assert!(v["checklist"][0]["detail"]
        .as_str()
        .unwrap()
        .contains("40%"));
    let (code, v) = call(port, "GET", "/document/cover_letter/12", None, &h, "").await;
    assert_eq!(
        (code, v["file_name"].as_str()),
        (200, Some("cover_letter-12.pdf"))
    );
    // Any other job keeps the general resume.
    let (_, v) = call(port, "POST", "/plan", None, &h, &plan(13)).await;
    assert_eq!(
        v["steps"],
        json!([{"field_id": "r", "action": "upload", "value": "resume"}])
    );
    for p in [
        "/document/resume/x",
        "/document/profile",
        "/document/resume/1/2",
    ] {
        let (code, _) = call(port, "GET", p, None, &h, "").await;
        assert_eq!(code, 404, "{p}");
    }
}
