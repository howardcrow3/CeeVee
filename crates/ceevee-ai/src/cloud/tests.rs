use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};

use super::redact::{find_phones, find_street_addresses, Redactor};
use super::*;
use crate::backend::{GenerateRequest, LlmBackend};
use crate::worker::{ModelWorker, Priority};

struct FakeSigner;
impl Signer for FakeSigner {
    fn sign(&self, timestamp: i64, body: &str) -> (String, String) {
        ("ab".repeat(32), format!("sig-{timestamp}-{}", body.len()))
    }
}

fn cloud_settings() -> AiSettings {
    AiSettings {
        engine: Engine::Cloud,
        consented: true,
        chosen: true,
        ..AiSettings::default()
    }
}

fn client(base: &str, settings: AiSettings) -> Arc<CloudClient> {
    let c = Arc::new(CloudClient::new(base, Arc::new(FakeSigner)));
    c.set_config(CloudConfig {
        settings,
        licence: Some("lic.sig".into()),
        phone: Some("+1 (206) 555-0142".into()),
        address: Some("1234 NE 5th St, Redmond".into()),
        app_version: "1.2.3".into(),
        platform: "macos".into(),
    });
    c
}

const SESSION: &str = r#"{"token":"tok1","expiresAt":"2099-01-01T00:00:00Z","plan":"turtle-ai-ceevee","credits":{"used":10,"limit":1000,"resetsAt":"2099-01-01T00:00:00Z"}}"#;

/// A local HTTP server that answers each connection with the next canned reply and keeps what it
/// was sent. `None` closes the connection without answering.
async fn serve(replies: Vec<(u16, &'static str, String)>) -> (String, Arc<Mutex<Vec<String>>>) {
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let seen = Arc::new(Mutex::new(Vec::new()));
    let seen2 = seen.clone();
    tokio::spawn(async move {
        for (status, ctype, body) in replies {
            let (mut s, _) = l.accept().await.unwrap();
            let mut got = Vec::new();
            let mut buf = vec![0u8; 16384];
            loop {
                let n = s.read(&mut buf).await.unwrap();
                got.extend_from_slice(&buf[..n]);
                let text = String::from_utf8_lossy(&got).to_string();
                if let Some((head, rest)) = text.split_once("\r\n\r\n") {
                    let len = head
                        .lines()
                        .find_map(|l| {
                            l.to_ascii_lowercase()
                                .strip_prefix("content-length:")
                                .map(|v| v.trim().parse::<usize>().unwrap())
                        })
                        .unwrap_or(0);
                    if rest.len() >= len {
                        break;
                    }
                }
                if n == 0 {
                    break;
                }
            }
            seen2
                .lock()
                .unwrap()
                .push(String::from_utf8_lossy(&got).to_string());
            let resp = format!(
                "HTTP/1.1 {status} X\r\ncontent-type: {ctype}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                body.len()
            );
            let _ = s.write_all(resp.as_bytes()).await;
        }
    });
    (base, seen)
}

fn json(status: u16, body: &str) -> (u16, &'static str, String) {
    (status, "application/json", body.to_owned())
}

async fn ask(
    c: &CloudClient,
    task: Option<&str>,
    prompt: &str,
    schema: Option<serde_json::Value>,
) -> (std::result::Result<client::Answer, CloudError>, Vec<String>) {
    let mut pieces = Vec::new();
    let cancel = AtomicBool::new(false);
    let r = c
        .answer(task, prompt, schema.as_ref(), &cancel, &mut |p| {
            pieces.push(p.to_owned())
        })
        .await;
    (r, pieces)
}

#[test]
fn errors_map_to_fallbacks_and_reauth() {
    let f = |s, b| classify(s, b);
    assert_eq!(
        f(402, r#"{"error_code":"CREDITS"}"#),
        CloudError::Fallback(Fallback::Credits)
    );
    assert_eq!(
        f(402, r#"{"error_code":"NO_PLAN"}"#),
        CloudError::Fallback(Fallback::NoPlan)
    );
    assert_eq!(f(429, ""), CloudError::Fallback(Fallback::Busy));
    assert_eq!(f(503, ""), CloudError::Fallback(Fallback::Unreachable));
    assert_eq!(
        f(502, r#"{"error_code":"MODEL"}"#),
        CloudError::Fallback(Fallback::Unreachable)
    );
    assert_eq!(f(401, r#"{"error_code":"TOKEN"}"#), CloudError::Reauth);
    assert_eq!(
        f(401, r#"{"error_code":"SIGNATURE"}"#),
        CloudError::Fallback(Fallback::Refused)
    );
    assert_eq!(f(403, ""), CloudError::Fallback(Fallback::Licence));
    assert_eq!(f(413, ""), CloudError::Fallback(Fallback::TooLarge));
    assert_eq!(f(400, "junk"), CloudError::Fallback(Fallback::Refused));
}

#[test]
fn banners_say_why_and_where_the_answer_came_from() {
    assert_eq!(
        Fallback::Credits.message(Some("2026-12-01T00:00:00Z")),
        "Cloud credits are used up until 1 Dec. Answered on this computer instead."
    );
    assert_eq!(
        Fallback::Unreachable.message(None),
        "Turtle AI cloud isn't reachable. Answered on this computer instead."
    );
    for f in [
        Fallback::Credits,
        Fallback::NoPlan,
        Fallback::Busy,
        Fallback::Licence,
        Fallback::TooLarge,
        Fallback::Refused,
    ] {
        assert!(f
            .message(None)
            .ends_with("Answered on this computer instead."));
    }
}

#[test]
fn tasks_map_to_features_and_service_task_names() {
    assert_eq!(Feature::of_task(Some("tailor_resume")), Feature::Tailor);
    assert_eq!(
        Feature::of_task(Some("write_cover_letter")),
        Feature::CoverLetter
    );
    assert_eq!(Feature::of_task(Some("score_match")), Feature::Score);
    assert_eq!(
        Feature::of_task(Some("interview_feedback")),
        Feature::Interview
    );
    assert_eq!(Feature::of_task(Some("import_resume")), Feature::Reading);
    assert_eq!(Feature::of_task(Some("draft_reply")), Feature::Email);
    assert_eq!(Feature::of_task(None), Feature::Chat);
    assert_eq!(Feature::of_task(Some("whatever")), Feature::Chat);
    assert_eq!(
        Feature::cloud_task(Some("tailor_resume")),
        "ceevee.tailor_resume"
    );
    assert_eq!(Feature::cloud_task(None), "ceevee.chat");
    assert_eq!(Feature::cloud_task(Some("made_up")), "ceevee.chat");
    // Every task the app has is one the service knows.
    for t in [
        crate::task::EXTRACT_POSTING.id,
        crate::task::IMPORT_RESUME.id,
        crate::task::SCORE_MATCH.id,
        crate::task::WRITE_COVER_LETTER.id,
        crate::task::LABEL_EMAIL.id,
        crate::task::DRAFT_REPLY.id,
        crate::task::TAILOR_RESUME.id,
        crate::task::INTERVIEW_QUESTIONS.id,
        crate::task::INTERVIEW_FEEDBACK.id,
    ] {
        assert_eq!(Feature::cloud_task(Some(t)), format!("ceevee.{t}"));
    }
    // The interview guide's parts run as the service's interview task. The ones that use
    // emails, or names found in them, follow the switch for emails.
    for t in [
        "interview_guide",
        "interview_about",
        "interview_news",
        "interview_process",
        "interview_asks",
    ] {
        assert_eq!(
            Feature::cloud_task(Some(t)),
            "ceevee.interview_questions",
            "{t}"
        );
    }
    for t in ["interview_guide", "interview_about", "interview_news"] {
        assert_eq!(Feature::of_task(Some(t)), Feature::Interview, "{t}");
    }
    for t in [
        "interview_process",
        "interview_asks",
        "form_fill_interviewers",
    ] {
        assert_eq!(Feature::of_task(Some(t)), Feature::Email, "{t}");
    }
    // Every feature has a cost to show.
    for f in Feature::ALL {
        assert!(f.info().credits >= 1, "{f:?}");
    }
}

#[test]
fn settings_default_to_local_and_cloud_needs_consent() {
    let s = AiSettings::parse(None);
    assert_eq!(s.engine, Engine::Local);
    assert!(s.hide_contact);
    assert!(!s.wants_cloud(Feature::Tailor));
    assert_eq!(AiSettings::parse(Some("not json")), AiSettings::default());
    let mut s = cloud_settings();
    assert!(s.wants_cloud(Feature::Tailor));
    assert!(
        !s.wants_cloud(Feature::Score),
        "scoring stays local by default"
    );
    s.consented = false;
    assert!(!s.wants_cloud(Feature::Tailor));
    // Older or partial JSON fills in the rest.
    let s = AiSettings::parse(Some(r#"{"engine":"cloud","consented":true}"#));
    assert!(s.wants_cloud(Feature::CoverLetter));
    let round = serde_json::to_string(&cloud_settings()).unwrap();
    assert_eq!(AiSettings::parse(Some(&round)), cloud_settings());
}

#[test]
fn next_month_start_rolls_over_the_year() {
    let d = |s: &str| s.parse::<chrono::DateTime<chrono::Utc>>().unwrap();
    assert_eq!(
        next_month_start(d("2026-11-28T22:00:00Z")),
        d("2026-12-01T00:00:00Z")
    );
    assert_eq!(
        next_month_start(d("2026-12-31T23:59:00Z")),
        d("2027-01-01T00:00:00Z")
    );
}

#[test]
fn phones_are_found_but_dates_and_money_are_not() {
    let text = "Call +1 (206) 555-0142 or 425.555.0199. Worked 2019-2021, \
                started 2020-01-31, salary $120,000. Order 12345.";
    assert_eq!(find_phones(text), vec!["+1 (206) 555-0142", "425.555.0199"]);
    assert!(find_phones("ID ABC2065550142").is_empty());
    assert_eq!(find_phones("tel: 2065550142"), vec!["2065550142"]);
    // Date ranges and lists of years are not phone numbers.
    assert!(find_phones("Acme Corp 2019-01 - 2021-06").is_empty());
    assert!(find_phones("Awards 2019 2020 2021").is_empty());
    assert!(find_phones("Acme 2019.01 – 2021.06, Remote").is_empty());
    assert_eq!(find_phones("call (206) 555-2019"), vec!["(206) 555-2019"]);
}

#[test]
fn street_addresses_are_found_but_cities_are_not() {
    assert_eq!(
        find_street_addresses("Lives at 1234 NE 5th St, Redmond WA"),
        vec!["1234 NE 5th St"]
    );
    assert_eq!(
        find_street_addresses("12 Oak Street\nSeattle, WA"),
        vec!["12 Oak Street"]
    );
    assert!(find_street_addresses("Led 12 engineers in Seattle").is_empty());
    assert!(find_street_addresses("Raised $5 million on Main Street").is_empty());
    // Ordinary resume sentences that happen to hold a street word.
    assert!(find_street_addresses("Grew revenue 40% and helped drive growth").is_empty());
    assert!(find_street_addresses("Led 5 engineers in a new way").is_empty());
    assert!(find_street_addresses("Hired 3 people to run the court").is_empty());
}

#[test]
fn contact_details_are_hidden_and_put_back() {
    let prompt = r#"{"name":"Ana","phone":"+1 (206) 555-0142","location":"1234 NE 5th St, Redmond","alt":"425-555-0199"} Seattle"#;
    let r = Redactor::for_text(
        prompt,
        Some("+1 (206) 555-0142"),
        Some("1234 NE 5th St, Redmond"),
    );
    let hidden = r.hide(prompt);
    assert!(!hidden.contains("555"), "{hidden}");
    assert!(!hidden.contains("1234 NE"), "{hidden}");
    assert!(
        hidden.contains("[phone]") && hidden.contains("[phone 2]") && hidden.contains("[address]")
    );
    assert!(hidden.contains("Seattle"), "cities stay");
    assert_eq!(r.restore(&hidden), prompt);
    // A city-only profile location is not hidden.
    let r = Redactor::for_text("Based in Seattle, WA", None, Some("Seattle, WA"));
    assert!(r.is_empty());
}

#[tokio::test]
async fn a_task_starts_a_session_signs_and_hides_contact_details() {
    let (base, seen) = serve(vec![
        json(200, SESSION),
        json(
            200,
            r#"{"text":"{\"letter\":\"Reach me at [phone].\"}","model":"sonnet","usage":{"inputTokens":800,"outputTokens":90,"credits":38},"credits":{"used":48,"limit":1000,"resetsAt":"2099-01-01T00:00:00Z"}}"#,
        ),
    ])
    .await;
    let c = client(&base, cloud_settings());
    let schema = serde_json::json!({"type":"object"});
    let (r, pieces) = ask(
        &c,
        Some("write_cover_letter"),
        "Profile: phone +1 (206) 555-0142",
        Some(schema),
    )
    .await;
    let a = r.unwrap();
    assert_eq!(a.text, r#"{"letter":"Reach me at +1 (206) 555-0142."}"#);
    assert_eq!(a.credits, 38);
    assert_eq!(pieces, vec![a.text.clone()]);
    let seen = seen.lock().unwrap().clone();
    assert!(seen[0].starts_with("POST /v1/session "), "{}", seen[0]);
    assert!(seen[0].contains(r#""licence":"lic.sig""#));
    assert!(seen[0].contains("x-ht-app: ceevee"));
    assert!(seen[0].contains(&format!("x-ht-install: {}", "ab".repeat(32))));
    assert!(seen[0].contains("x-ht-signature: sig-"));
    assert!(seen[1].starts_with("POST /v1/task "));
    assert!(seen[1].contains("authorization: Bearer tok1"));
    assert!(seen[1].contains(r#""task":"ceevee.write_cover_letter""#));
    assert!(seen[1].contains("[phone]"));
    assert!(!seen[1].contains("555-0142"), "the phone never leaves");
    let st = c.status();
    assert_eq!(st.plan.as_deref(), Some("turtle-ai-ceevee"));
    assert_eq!(st.credits.unwrap().used, 48);
}

#[tokio::test]
async fn contact_details_are_sent_when_the_setting_is_off() {
    let (base, seen) = serve(vec![
        json(200, SESSION),
        json(200, r#"{"text":"{}","usage":{"credits":1}}"#),
    ])
    .await;
    let mut s = cloud_settings();
    s.hide_contact = false;
    let c = client(&base, s);
    let (r, _) = ask(
        &c,
        Some("score_match"),
        "phone 206-555-0142",
        Some(serde_json::json!({})),
    )
    .await;
    r.unwrap();
    assert!(seen.lock().unwrap()[1].contains("206-555-0142"));
}

#[tokio::test]
async fn out_of_credits_falls_back_and_stays_local_until_the_reset() {
    let (base, _) = serve(vec![
        json(200, SESSION),
        json(402, r#"{"error_code":"CREDITS","error":"used up"}"#),
    ])
    .await;
    let c = client(&base, cloud_settings());
    let (r, _) = ask(&c, Some("tailor_resume"), "x", Some(serde_json::json!({}))).await;
    assert_eq!(r.unwrap_err(), CloudError::Fallback(Fallback::Credits));
    // The month's reset comes from the last credits seen.
    assert_eq!(
        c.status().out_until.as_deref(),
        Some("2099-01-01T00:00:00Z")
    );
    assert_eq!(
        c.decide(Feature::Tailor, chrono::Utc::now()),
        Err(Some(Fallback::Credits))
    );
    // After the reset the cloud is tried again.
    let later = "2099-01-02T00:00:00Z".parse().unwrap();
    assert_eq!(c.decide(Feature::Tailor, later), Ok(()));
}

#[tokio::test]
async fn an_expired_token_gets_one_new_session() {
    let (base, seen) = serve(vec![
        json(200, SESSION),
        json(401, r#"{"error_code":"TOKEN"}"#),
        json(200, SESSION),
        json(200, r#"{"text":"{}","usage":{"credits":1}}"#),
    ])
    .await;
    let c = client(&base, cloud_settings());
    let (r, _) = ask(&c, Some("score_match"), "x", Some(serde_json::json!({}))).await;
    assert_eq!(r.unwrap().text, "{}");
    let paths: Vec<String> = seen
        .lock()
        .unwrap()
        .iter()
        .map(|r| r.split(' ').nth(1).unwrap_or_default().to_owned())
        .collect();
    assert_eq!(
        paths,
        ["/v1/session", "/v1/task", "/v1/session", "/v1/task"]
    );
}

#[tokio::test]
async fn busy_paused_and_offline_fall_back() {
    for (status, want) in [
        (429, Fallback::Busy),
        (503, Fallback::Unreachable),
        (502, Fallback::Unreachable),
    ] {
        let (base, _) = serve(vec![json(200, SESSION), json(status, "{}")]).await;
        let c = client(&base, cloud_settings());
        let (r, _) = ask(&c, Some("score_match"), "x", Some(serde_json::json!({}))).await;
        assert_eq!(r.unwrap_err(), CloudError::Fallback(want), "{status}");
    }
    let c = client("http://127.0.0.1:1", cloud_settings());
    let (r, _) = ask(&c, None, "x", None).await;
    assert_eq!(r.unwrap_err(), CloudError::Fallback(Fallback::Unreachable));
}

#[tokio::test]
async fn after_an_unreachable_cloud_requests_stay_local_for_a_while() {
    let c = client("http://127.0.0.1:1", cloud_settings());
    let (r, _) = ask(&c, Some("score_match"), "x", Some(serde_json::json!({}))).await;
    assert_eq!(r.unwrap_err(), CloudError::Fallback(Fallback::Unreachable));
    let now = chrono::Utc::now();
    assert_eq!(
        c.decide(Feature::Tailor, now),
        Err(Some(Fallback::Unreachable))
    );
    assert_eq!(
        c.decide(Feature::Tailor, now + chrono::Duration::minutes(3)),
        Ok(())
    );
}

#[tokio::test]
async fn cancelling_stops_waiting_for_a_slow_cloud() {
    // A server that accepts the connection and never answers.
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((s, _)) = l.accept().await {
            held.push(s);
        }
    });
    let c = client(&base, cloud_settings());
    let cancel = Arc::new(AtomicBool::new(false));
    let flag = cancel.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(300)).await;
        flag.store(true, std::sync::atomic::Ordering::Relaxed);
    });
    let started = std::time::Instant::now();
    let r = c.answer(None, "x", None, &cancel, &mut |_| {}).await;
    assert_eq!(r.unwrap_err(), CloudError::Cancelled);
    assert!(started.elapsed() < Duration::from_secs(3));
}

#[tokio::test]
async fn no_licence_still_asks_the_cloud_for_the_install_trial() {
    // The 14-day trial has no licence: the service gives the install its own 100 credits.
    let (base, seen) = serve(vec![
        (
            200,
            "application/json",
            r#"{"token":"tok1","expiresAt":"2099-01-01T00:00:00Z","plan":"trial-install","credits":{"used":0,"limit":100,"resetsAt":null}}"#.into(),
        ),
        (
            200,
            "application/json",
            r#"{"text":"{}","model":"haiku","usage":{"inputTokens":9,"outputTokens":2,"credits":1},"credits":{"used":1,"limit":100,"resetsAt":null}}"#.into(),
        ),
    ])
    .await;
    let c = Arc::new(CloudClient::new(&base, Arc::new(FakeSigner)));
    c.set_config(CloudConfig {
        settings: cloud_settings(),
        app_version: "1.2.3".into(),
        platform: "macos".into(),
        ..CloudConfig::default()
    });
    assert_eq!(c.decide(Feature::Chat, chrono::Utc::now()), Ok(()));
    let schema = serde_json::json!({"type":"object"});
    let (r, _) = ask(&c, Some("import_resume"), "Resume text", Some(schema)).await;
    assert_eq!(r.unwrap().credits, 1);
    let seen = seen.lock().unwrap().clone();
    assert!(seen[0].starts_with("POST /v1/session "), "{}", seen[0]);
    assert!(seen[0].contains(r#""licence":null"#), "{}", seen[0]);
    let st = c.status();
    assert_eq!(st.plan.as_deref(), Some("trial-install"));
    assert_eq!(st.credits.unwrap().resets_at, None);
}

#[tokio::test]
async fn used_up_trial_stays_local_without_asking_again() {
    let c = client("http://127.0.0.1:1", cloud_settings());
    c.set_config(CloudConfig {
        settings: cloud_settings(),
        ..CloudConfig::default()
    });
    c.note_error(&CloudError::Fallback(Fallback::NoPlan));
    assert_eq!(
        c.decide(Feature::Chat, chrono::Utc::now()),
        Err(Some(Fallback::NoPlan))
    );
}

#[tokio::test]
async fn chat_streams_ndjson() {
    let stream = "{\"type\":\"delta\",\"text\":\"Hello \"}\n{\"type\":\"delta\",\"text\":\"there\"}\n{\"type\":\"done\",\"model\":\"haiku\",\"usage\":{\"credits\":2},\"credits\":{\"used\":12,\"limit\":1000,\"resetsAt\":\"2099-01-01T00:00:00Z\"}}\n";
    let (base, seen) = serve(vec![
        json(200, SESSION),
        (200, "application/x-ndjson", stream.to_owned()),
    ])
    .await;
    let c = client(&base, cloud_settings());
    let (r, pieces) = ask(&c, None, "Make it shorter", None).await;
    let a = r.unwrap();
    assert_eq!(a.text, "Hello there");
    assert_eq!(a.credits, 2);
    assert_eq!(pieces, vec!["Hello there"], "the whole answer, once");
    let req = seen.lock().unwrap()[1].clone();
    assert!(req.starts_with("POST /v1/chat "));
    assert!(req.contains(r#""task":"ceevee.chat""#));
    assert!(
        req.contains(r#""messages":[{"content":"Make it shorter","role":"user"}]"#)
            || req.contains(r#""role":"user""#)
    );
    assert_eq!(c.status().credits.unwrap().used, 12);
}

#[tokio::test]
async fn a_chat_stream_that_breaks_falls_back() {
    let stream = "{\"type\":\"delta\",\"text\":\"Hel\"}\n{\"type\":\"error\",\"error_code\":\"MODEL\",\"error\":\"throttled\"}\n";
    let (base, _) = serve(vec![
        json(200, SESSION),
        (200, "application/x-ndjson", stream.to_owned()),
    ])
    .await;
    let c = client(&base, cloud_settings());
    let (r, _) = ask(&c, None, "x", None).await;
    assert_eq!(r.unwrap_err(), CloudError::Fallback(Fallback::Unreachable));
    // A stream cut off before "done" is not trusted either.
    let (base, _) = serve(vec![
        json(200, SESSION),
        (
            200,
            "application/x-ndjson",
            "{\"type\":\"delta\",\"text\":\"Hel\"}\n".to_owned(),
        ),
    ])
    .await;
    let c = client(&base, cloud_settings());
    let (r, _) = ask(&c, None, "x", None).await;
    assert_eq!(r.unwrap_err(), CloudError::Fallback(Fallback::Unreachable));
}

/// A local engine that answers with fixed text and counts its calls.
struct FakeLocal(Arc<Mutex<u32>>);
impl LlmBackend for FakeLocal {
    fn load(&mut self) -> ceevee_core::Result<()> {
        Ok(())
    }
    fn unload(&mut self) {}
    fn is_loaded(&self) -> bool {
        true
    }
    fn generate(
        &mut self,
        _req: &GenerateRequest,
        _cancel: &AtomicBool,
        on_token: &mut dyn FnMut(&str),
    ) -> ceevee_core::Result<String> {
        *self.0.lock().unwrap() += 1;
        on_token("local");
        Ok("local".into())
    }
}

fn routed(c: Arc<CloudClient>, local_ok: bool) -> (ModelWorker, Arc<Mutex<u32>>) {
    let calls = Arc::new(Mutex::new(0));
    let calls2 = calls.clone();
    let backend = RoutedBackend::new(
        c,
        Box::new(move || {
            if local_ok {
                Ok(Box::new(FakeLocal(calls2.clone())) as Box<dyn LlmBackend>)
            } else {
                Err(ceevee_core::Error::Other(
                    "Download the model in Settings first.".into(),
                ))
            }
        }),
    );
    (ModelWorker::spawn(backend, Duration::from_secs(60)), calls)
}

async fn run(w: &ModelWorker, task: Option<&str>) -> ceevee_core::Result<String> {
    let mut req = GenerateRequest::new("prompt");
    req.task = task.map(str::to_owned);
    req.schema = task.map(|_| serde_json::json!({}));
    w.submit(Priority::Interactive, req, None)
        .result
        .await
        .unwrap()
}

#[tokio::test]
async fn the_worker_uses_the_cloud_for_chosen_features_only() {
    let (base, _) = serve(vec![
        json(200, SESSION),
        json(200, r#"{"text":"cloud","usage":{"credits":40}}"#),
    ])
    .await;
    let c = client(&base, cloud_settings());
    let (w, calls) = routed(c.clone(), true);
    assert_eq!(run(&w, Some("tailor_resume")).await.unwrap(), "cloud");
    let last = c.status().last.unwrap();
    assert!(last.cloud && last.fallback.is_none());
    assert_eq!(last.credits, 40);
    assert_eq!(last.sent, "Your resume and the job listing");
    assert!(
        c.status().last_chat.is_none(),
        "only chat answers set last_chat"
    );
    // Scoring stays on this computer by default and never contacts the service.
    assert_eq!(run(&w, Some("score_match")).await.unwrap(), "local");
    assert_eq!(*calls.lock().unwrap(), 1);
    let last = c.status().last.unwrap();
    assert!(!last.cloud && last.fallback.is_none() && last.message.is_empty());
}

#[tokio::test]
async fn the_worker_answers_locally_when_the_cloud_cannot() {
    let (base, _) = serve(vec![
        json(200, SESSION),
        json(503, r#"{"error_code":"PAUSED"}"#),
    ])
    .await;
    let c = client(&base, cloud_settings());
    let (w, calls) = routed(c.clone(), true);
    assert_eq!(run(&w, Some("tailor_resume")).await.unwrap(), "local");
    assert_eq!(*calls.lock().unwrap(), 1);
    let last = c.status().last.unwrap();
    assert_eq!(last.fallback, Some(Fallback::Unreachable));
    assert_eq!(
        last.message,
        "Turtle AI cloud isn't reachable. Answered on this computer instead."
    );
}

#[tokio::test]
async fn cloud_down_and_no_local_model_says_both() {
    let c = client("http://127.0.0.1:1", cloud_settings());
    let (w, _) = routed(c, false);
    let e = run(&w, None).await.unwrap_err().to_string();
    assert!(e.starts_with("Turtle AI cloud isn't reachable."), "{e}");
    assert!(e.contains("local AI isn't installed"), "{e}");
}

#[tokio::test]
async fn local_choice_with_no_model_keeps_the_old_error() {
    let c = client("http://127.0.0.1:1", AiSettings::default());
    let (w, _) = routed(c, false);
    let e = run(&w, Some("tailor_resume"))
        .await
        .unwrap_err()
        .to_string();
    assert_eq!(e, "Download the model in Settings first.");
}

#[tokio::test]
async fn company_news_sends_only_the_company_and_asks_again_with_the_same_words() {
    let story = r#"{"headline":"Orbit Labs opens in Austin","summary":"A second office.","date":"2027-01-02","kind":"growth","sources":[{"title":"Orbit grows","outlet":"Austin Daily","url":"https://a.example/1","date":"2027-01-02","from":"search"}]}"#;
    let ready = format!(
        r#"{{"status":"ready","as_of":"2027-01-05","company":{{}},"stories":[{story},{{"headline":"New kind","summary":"","date":"","kind":"something_new","sources":[]}}],"note":""}}"#
    );
    let (base, seen) = serve(vec![
        json(202, r#"{"status":"working","retry_after":0}"#),
        // One missed answer on the way does not end the lookup.
        json(502, r#"{"error_code":"NEWS"}"#),
        json(200, &ready),
    ])
    .await;
    // It works the same for someone who keeps the AI on their computer, and uses no session.
    let c = client(&base, AiSettings::default());
    let got = c
        .company_news("Orbit Labs", "https://orbitlabs.com/")
        .await
        .unwrap();
    assert_eq!(got[0].kind, news::NewsKind::Growth);
    assert_eq!(got[0].sources[0].outlet, "Austin Daily");
    assert_eq!(got[1].kind, news::NewsKind::Other);
    let seen = seen.lock().unwrap();
    let bodies: Vec<&str> = seen
        .iter()
        .map(|r| r.split_once("\r\n\r\n").unwrap().1)
        .collect();
    assert_eq!(bodies, [bodies[0]; 3]);
    assert!(seen[0].starts_with("POST /v1/company-news"));
    assert!(!seen[0].to_lowercase().contains("authorization"));
    let sent: serde_json::Value = serde_json::from_str(bodies[0]).unwrap();
    let keys: Vec<&String> = sent.as_object().unwrap().keys().collect();
    assert_eq!(keys, ["name", "request_id", "website"]);
    let id = sent["request_id"].as_str().unwrap();
    let parts: Vec<usize> = id.split('-').map(str::len).collect();
    assert_eq!(parts, [8, 4, 4, 4, 12]);
}

#[tokio::test]
async fn company_news_errors_leave_the_cloud_ai_alone() {
    let (base, _) = serve(vec![
        json(429, r#"{"error_code":"NEWS_LIMIT"}"#),
        json(503, r#"{"error_code":"NEWS_OFF"}"#),
        json(401, r#"{"error_code":"SIGNATURE"}"#),
    ])
    .await;
    let c = client(&base, cloud_settings());
    for want in [
        news::NewsError::Limit,
        news::NewsError::NotNow,
        news::NewsError::Refused,
        news::NewsError::Unreachable,
    ] {
        assert_eq!(c.company_news("Orbit Labs", "").await, Err(want));
    }
    assert!(c.decide(Feature::Chat, chrono::Utc::now()).is_ok());
}
