//! The whole batch in a real browser, against a form served from this computer: read it, answer what is
//! open, approve, send, and check what the "employer" received. Uses `CEEVEE_CHROME` if set, else the
//! installed Chrome or Edge, and skips when there is none.

use std::io::{Read, Write};
use std::sync::{Arc, Mutex};

use ceevee_agent::batch::{self, End, Next, State};
use ceevee_agent::batch_run::{check_one, send_one};
use ceevee_apply::chrome::{find_browser, ChromeDriver};
use ceevee_db::Db;
use ceevee_docs::store::{self, DocKind};
use ceevee_profile::repo::{set_basics, Basics};
use ceevee_search::postings::{ingest, Ingest, NewPosting};

const NOW: &str = "2026-12-28T09:00:00Z";

const FORM: &str = r#"<!doctype html><html><body><h1>Analyst</h1>
<form id="f">
  <label for="fn">First Name *</label><input id="fn" required>
  <label for="ln">Last Name *</label><input id="ln" required>
  <label for="em">Email *</label><input id="em" type="email" required>
  <label for="cv">Resume/CV *</label><input id="cv" type="file" required>
  <label for="why">Why do you want to work here? *</label><textarea id="why" required></textarea>
  <label for="sp">Will you require sponsorship? *</label>
  <select id="sp" required><option value="">Select</option><option>Yes</option><option>No</option></select>
  <fieldset aria-required="true"><legend>Which cities could you work in? <span>*</span></legend>
    <div><input type="checkbox" id="c1" name="q1[]" value="1"><label for="c1">Boston</label></div>
    <div><input type="checkbox" id="c2" name="q1[]" value="2" checked><label for="c2">Denver</label></div>
    <div><input type="checkbox" id="c3" name="q1[]" value="3"><label for="c3">Seattle</label></div></fieldset>
  <fieldset aria-required="true"><legend>I will settle disputes by arbitration. <span>*</span></legend>
    <div><input type="checkbox" id="ok" name="q2[]" value="4" required><label for="ok">Acknowledge</label></div></fieldset>
  <button id="submit">Submit application</button>
</form>
<script>
  document.getElementById('f').addEventListener('submit', async (e) => {
    e.preventDefault();
    const v = (id) => document.getElementById(id).value;
    const sent = [v('fn'), v('ln'), v('em'), document.getElementById('cv').files.length, v('why'), v('sp'), ...['c1', 'c2', 'c3', 'ok'].map((id) => +document.getElementById(id).checked)];
    await fetch('/sent', { method: 'POST', body: sent.join('|') });
    document.body.innerHTML = '<h1>Thank you for applying</h1><p>Your application has been submitted.</p>';
  });
</script></body></html>"#;

/// Serve the form and keep every application posted to it.
fn employer() -> (String, Arc<Mutex<Vec<String>>>) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/jobs/7", listener.local_addr().unwrap());
    let received = Arc::new(Mutex::new(Vec::new()));
    let keep = received.clone();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = String::new();
            let mut buf = [0u8; 4096];
            // The body can arrive after the headers.
            loop {
                let n = stream.read(&mut buf).unwrap_or(0);
                request.push_str(&String::from_utf8_lossy(&buf[..n]));
                let body = request.split_once("\r\n\r\n").map(|(_, b)| b.len());
                if n == 0 || body.is_some_and(|b| !request.starts_with("POST") || b > 0) {
                    break;
                }
            }
            if request.starts_with("POST /sent") {
                let body = request.split_once("\r\n\r\n").unwrap().1;
                keep.lock().unwrap().push(body.to_string());
            }
            let reply = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{FORM}",
                FORM.len()
            );
            let _ = stream.write_all(reply.as_bytes());
        }
    });
    (url, received)
}

#[tokio::test]
async fn an_approved_application_reaches_the_employer_once() {
    let Some(exe) = std::env::var("CEEVEE_CHROME")
        .ok()
        .map(Into::into)
        .or_else(find_browser)
    else {
        eprintln!("no Chrome or Edge found; skipping");
        return;
    };
    let (url, received) = employer();
    let db = Db::open_in_memory().await.unwrap();
    let basics = Basics {
        full_name: "Ada Lovelace".into(),
        email: Some("ada@example.com".into()),
        ..Basics::default()
    };
    set_basics(&db, &basics).await.unwrap();
    let cv = r#"{"basics":{"name":"Ada Lovelace"}}"#;
    store::create(&db, DocKind::BaseResume, "Base", None, None, cv, "test")
        .await
        .unwrap();
    let posting = NewPosting {
        source: "test".into(),
        url,
        company: "Acme".into(),
        title: "Analyst".into(),
        location: None,
        level: None,
        pay: None,
        body: None,
    };
    let Ingest::New(job) = ingest(&db, &posting, NOW).await.unwrap() else {
        panic!("not new")
    };
    let dir = tempfile::tempdir().unwrap();
    let profile = dir.path().join("profile");

    batch::add(&db, &[job], NOW).await.unwrap();
    let item = batch::next_to_check(&db).await.unwrap().unwrap();
    let mut driver = ChromeDriver::launch(&exe, &profile, true).await.unwrap();
    let found = check_one(&db, &mut driver, None, &item, dir.path())
        .await
        .unwrap();
    driver.close().await.unwrap();
    batch::checked(&db, item.id, &found).await.unwrap();
    for (at, q) in found.questions.iter().enumerate() {
        let answer = match q.label.as_str() {
            l if l.contains("sponsorship") => "No",
            l if l.contains("Why") => "I like maps.",
            l if l.contains("cities") => "Boston\nSeattle",
            "I will settle disputes by arbitration.: Acknowledge" => "yes",
            _ => continue,
        };
        batch::set_answer(&db, item.id, at, answer).await.unwrap();
    }
    assert!(received.lock().unwrap().is_empty(), "nothing goes out yet");

    batch::approve(&db, &[item.id], NOW).await.unwrap();
    let Next::Send(item) = batch::next_to_send(&db, NOW).await.unwrap() else {
        panic!("nothing to send")
    };
    let mut driver = ChromeDriver::launch(&exe, &profile, true).await.unwrap();
    let end = send_one(&db, &mut driver, &item, dir.path()).await;
    driver.close().await.unwrap();
    assert_eq!(end, End::Sent);
    batch::finished(&db, item.id, &end).await.unwrap();
    assert_eq!(batch::get(&db, item.id).await.unwrap().state, State::Sent);
    assert_eq!(batch::next_to_send(&db, NOW).await.unwrap(), Next::Nothing);
    assert_eq!(
        *received.lock().unwrap(),
        ["Ada|Lovelace|ada@example.com|1|I like maps.|No|1|0|1|1"]
    );
}
