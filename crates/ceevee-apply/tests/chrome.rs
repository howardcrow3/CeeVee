//! Runs the engine against a real browser and a local form. Uses `CEEVEE_CHROME` if set, else the
//! installed Chrome or Edge, and skips when there is none.
#![cfg(feature = "chrome")]

use ceevee_apply::chrome::ChromeDriver;
use ceevee_apply::engine::{fill_application, Answers, BrowserDriver, Input};

fn browser() -> Option<std::path::PathBuf> {
    let found = std::env::var("CEEVEE_CHROME")
        .ok()
        .map(Into::into)
        .or_else(ceevee_apply::chrome::find_browser);
    if found.is_none() {
        eprintln!("no Chrome or Edge found; skipping");
    }
    found
}

/// Two browsers at a time. With one per test all starting at once, a small CI machine could leave a
/// browser without an answer for the 30 seconds after which a request is given up.
static TURNS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(2);

/// Serve `body` as a web page from a free local port, for as long as the test runs.
fn serve(body: &'static str) -> String {
    use std::io::{Read, Write};
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/form.html", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            // One thread each: Chrome may open a spare connection and send nothing on it, and reading
            // that one must not hold up the real request.
            std::thread::spawn(move || {
                let mut buf = [0u8; 2048];
                if !matches!(stream.read(&mut buf), Ok(n) if n > 0) {
                    return;
                }
                let reply = format!(
                    "HTTP/1.1 200 OK\r\ncontent-type: text/html; charset=utf-8\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(reply.as_bytes());
            });
        }
    });
    url
}

const FORM: &str = r#"<!doctype html><html><body>
<form id="f" onsubmit="return false">
  <label for="fn">First Name *</label><input id="fn" required>
  <label>Last Name <input id="ln"></label>
  <input id="em" type="email" aria-label="Email">
  <label for="wa">Are you legally authorized to work in the US?</label>
  <select id="wa"><option>Select</option><option>Yes</option><option>No</option></select>
  <label for="cv">Resume/CV</label><input id="cv" type="file">
  <textarea aria-label="Why us?"></textarea>
  <input type="hidden" id="h" value="x">
  <button id="submit">Submit application</button>
</form></body></html>"#;

#[tokio::test]
async fn fills_a_real_form_and_never_submits() {
    let Some(exe) = browser() else { return };
    let _turn = TURNS.acquire().await.unwrap();
    let dir = std::env::temp_dir().join(format!("ceevee-chrome-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let resume = dir.join("resume.pdf");
    std::fs::write(&resume, b"%PDF-1.4 test").unwrap();

    let mut d = ChromeDriver::launch(&exe, &dir.join("profile"), true)
        .await
        .unwrap();
    let mut a = Answers {
        first_name: "Ada".into(),
        last_name: "Lovelace".into(),
        email: "ada@example.com".into(),
        resume_pdf: Some(resume.display().to_string()),
        ..Answers::default()
    };
    a.saved.insert("authorized to work".into(), "Yes".into());
    // The page is served from 127.0.0.1: the engine only opens http(s) addresses.
    let url = serve(FORM);
    let report = fill_application(&mut d, &url, &a).await.unwrap();

    assert_eq!(report.filled.len(), 5, "{report:?}");
    assert_eq!(
        report.skipped.len(),
        1,
        "the free-text question is left alone"
    );
    // Read the values back out of the page.
    let values = d.page_text().await.unwrap();
    assert!(values.contains("First Name"));
    let json = d
        .evaluate_for_test(
            "JSON.stringify([fn.value, ln.value, em.value, wa.value, cv.files.length])",
        )
        .await
        .unwrap();
    assert_eq!(json, r#"["Ada","Lovelace","ada@example.com","Yes",1]"#);
    d.close().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

const SUBMITTABLE: &str = r#"<!doctype html><html><body>
<p id="msg">Review your application</p>
<button id="open">Apply now</button>
<button id="send" onclick="document.getElementById('msg').textContent='Thank you for applying!'">Submit your application</button>
</body></html>"#;

const NO_FINAL: &str = r#"<!doctype html><html><body>
<p id="msg">Step 1 of 3</p>
<button onclick="document.getElementById('msg').textContent='clicked'">Apply now</button>
<button onclick="document.getElementById('msg').textContent='clicked'">Continue</button>
</body></html>"#;

#[tokio::test]
async fn presses_only_a_final_submit_button() {
    let Some(exe) = browser() else { return };
    let _turn = TURNS.acquire().await.unwrap();
    let dir = std::env::temp_dir().join(format!("ceevee-chrome-submit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut d = ChromeDriver::launch(&exe, &dir.join("profile"), true)
        .await
        .unwrap();
    d.goto(&serve(NO_FINAL)).await.unwrap();
    // "Apply now" and "Continue" are not final: nothing is pressed.
    assert!(!d.click_submit().await.unwrap());
    assert!(d.page_text().await.unwrap().contains("Step 1 of 3"));
    d.goto(&serve(SUBMITTABLE)).await.unwrap();
    let out = ceevee_apply::submit::submit_application(&mut d)
        .await
        .unwrap();
    assert_eq!(out, ceevee_apply::submit::Outcome::Submitted);
    let _ = d.close().await;
}

/// The ways real forms ask a question with a set of choices. The Yes / No buttons have no `type`, so
/// pressing one also submits the form, unless something stops it.
const CHOICES: &str = r##"<!doctype html><html><body>
<form id="f">
  <label for="em">Email</label><input id="em" type="email">
  <label for="fn">Full name<span>✱</span></label><input id="fn">
  <div><p>Are you legally authorized to work here?*</p>
    <label><input type="radio" name="auth" value="1" required><span>Yes</span></label>
    <label><input type="radio" name="auth" value="0"><span>No</span></label></div>
  <div><label class="_heading _required_1">Will you require sponsorship?</label>
    <div role="group" id="spon"><button aria-pressed="false">Yes</button><button aria-pressed="false">No</button><input type="checkbox"></div></div>
  <fieldset><legend>Veteran status</legend>
    <input type="radio" name="vet" id="v1" style="position:absolute;width:0;height:0"><label for="v1">I am a veteran</label>
    <input type="radio" name="vet" id="v2" style="position:absolute;width:0;height:0"><label for="v2">Decline to answer</label></fieldset>
  <div role="radiogroup" aria-labelledby="rel"><span id="rel">Disability status</span>
    <div role="radio" aria-checked="false">Yes</div><div role="radio" aria-checked="false">No</div></div>
  <fieldset><legend>Do you like tea?</legend>
    <label><input type="radio" name="tea">Yes</label><label><input type="radio" name="tea">No</label></fieldset>
  <button>Submit application</button>
</form>
<script>
  window.submits = 0;
  f.addEventListener('submit', (e) => { e.preventDefault(); window.submits += 1; });
  for (const b of document.querySelectorAll('#spon button')) b.onclick = () => {
    // The page draws the press a moment later, as a script framework does.
    setTimeout(() => { for (const x of document.querySelectorAll('#spon button')) x.setAttribute('aria-pressed', String(x === b)); }, 60);
  };
</script></body></html>"##;

#[tokio::test]
async fn answers_radio_buttons_and_yes_no_buttons() {
    let Some(exe) = browser() else { return };
    let _turn = TURNS.acquire().await.unwrap();
    let dir = std::env::temp_dir().join(format!("ceevee-chrome-choices-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut d = ChromeDriver::launch(&exe, &dir.join("profile"), true)
        .await
        .unwrap();
    let mut a = Answers {
        first_name: "Ada".into(),
        last_name: "Lovelace".into(),
        email: "ada@example.com".into(),
        ..Answers::default()
    };
    for (question, answer) in [
        ("authorized to work", "Yes"),
        ("sponsorship", "No"),
        ("veteran", "Decline to answer"),
        ("disability", "Yes"),
    ] {
        a.saved.insert(question.into(), answer.into());
    }
    let report = fill_application(&mut d, &serve(CHOICES), &a).await.unwrap();

    let filled: Vec<_> = report
        .filled
        .iter()
        .map(|f| (f.label.as_str(), f.value.as_str()))
        .collect();
    assert_eq!(
        filled,
        [
            ("Email", "ada@example.com"),
            ("Full name", "Ada Lovelace"),
            ("Are you legally authorized to work here?", "Yes"),
            ("Will you require sponsorship?", "No"),
            ("Veteran status", "Decline to answer"),
        ],
        "{report:?}"
    );
    // The page never showed this one as picked, so it is handed back and blocks submitting.
    assert_eq!(report.missing_required(), ["Disability status"]);
    assert_eq!(report.skipped.len(), 2, "one more, about tea: {report:?}");

    let page = d
        .evaluate_for_test(
            "JSON.stringify([...document.querySelectorAll('input[type=radio]')].map((r) => r.checked)
               .concat([...document.querySelectorAll('#spon button')].map((b) => b.getAttribute('aria-pressed')), window.submits, typeof CeeVeeLib))",
        )
        .await
        .unwrap();
    assert_eq!(
        page,
        r#"[true,false,false,true,false,false,"false","true",0,"undefined"]"#
    );
    d.close().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// The fields are in the page from the start, and shown a little later.
const HIDDEN_AT_FIRST: &str = r#"<!doctype html><html><body><div id="r" style="display:none">
<label>Email <input id="em"></label></div>
<script>setTimeout(() => { r.style.display = ''; }, 2000);</script></body></html>"#;

#[tokio::test]
async fn reads_a_form_the_page_shows_late() {
    let Some(exe) = browser() else { return };
    let _turn = TURNS.acquire().await.unwrap();
    let dir = std::env::temp_dir().join(format!("ceevee-chrome-shown-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut d = ChromeDriver::launch(&exe, &dir.join("profile"), true)
        .await
        .unwrap();
    d.goto(&serve(HIDDEN_AT_FIRST)).await.unwrap();
    assert_eq!(d.fields().await.unwrap().len(), 1);
    d.close().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// How Greenhouse, Lever and Ashby write tick boxes, and one with nothing to say what it is for.
const BOXES: &str = r#"<!doctype html><html><body>
<label>Email <input id="em"></label>
<fieldset id="g"><legend>Where could you work?<span>*</span></legend>
  <div><input type="checkbox" id="a1" name="q[]" required><label for="a1">Boston</label></div>
  <div><input type="checkbox" id="a2" name="q[]" required><label for="a2">Denver</label></div></fieldset>
<li id="l"><div><div class="application-label"><div class="text">Languages<span class="required">✱</span></div></div><ul>
  <li><label><input type="checkbox" name="cards[0]" value="Dutch"><span>Dutch</span></label></li>
  <li><label><input type="checkbox" name="cards[0]" value="French"><span>French</span></label></li>
  <li><label><input type="checkbox" value="Custom"><span>Custom</span></label><input type="text" name="cards[0]" style="display:none"></li></ul></div></li>
<fieldset id="h"><label class="_heading _required" for="none">How did you hear about us?</label>
  <div><span><input type="checkbox" id="b1" name="LinkedIn"></span><label for="b1">LinkedIn</label></div>
  <div><span><input type="checkbox" id="b2" name="A friend"></span><label for="b2">A friend</label></div></fieldset>
<fieldset id="s"><label class="_heading _required" for="none">Arbitration agreement</label>
  <div><input type="checkbox" id="c1" name="x"><label for="c1">I acknowledge the agreement</label></div></fieldset>
<p><label><input type="checkbox" id="d1" name="y">I consent to text messages about this and any other job</label></p>
</body></html>"#;

#[tokio::test]
async fn reads_tick_boxes_as_one_question_with_what_it_asks() {
    let Some(exe) = browser() else { return };
    let _turn = TURNS.acquire().await.unwrap();
    let dir = std::env::temp_dir().join(format!("ceevee-chrome-boxes-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut d = ChromeDriver::launch(&exe, &dir.join("profile"), true)
        .await
        .unwrap();
    d.goto(&serve(BOXES)).await.unwrap();
    let fields = d.fields().await.unwrap();
    let several = |o: &[&str]| Input::Several(o.iter().map(|s| s.to_string()).collect());
    let read: Vec<_> = fields[1..]
        .iter()
        .map(|f| (f.label.as_str(), f.input.clone(), f.required))
        .collect();
    assert_eq!(
        read,
        [
            (
                "Where could you work?",
                several(&["Boston", "Denver"]),
                true
            ),
            ("Languages", several(&["Dutch", "French", "Custom"]), true),
            (
                "How did you hear about us?",
                several(&["LinkedIn", "A friend"]),
                true
            ),
            (
                "Arbitration agreement: I acknowledge the agreement",
                Input::Checkbox,
                true
            ),
            (
                "I consent to text messages about this and any other job",
                Input::Checkbox,
                false
            ),
        ]
    );
    assert!(d.fill(&fields[2].id, "Dutch\nFrench").await.unwrap());
    assert!(d.fill(&fields[2].id, "French").await.unwrap());
    assert!(!d.fill(&fields[1].id, "Paris").await.unwrap());
    let ticked = d
        .evaluate_for_test("[...document.querySelectorAll('input[type=checkbox]')].map((b) => +b.checked).join('')")
        .await
        .unwrap();
    assert_eq!(ticked, "000100000");
    d.close().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Ashby and others send an empty page and build the form by script, a part at a time.
const LATE: &str = r#"<!doctype html><html><body><div id="r"></div><script>
  setTimeout(() => { r.innerHTML = '<label>First name <input id="fn"></label>'; }, 700);
  setTimeout(() => { r.insertAdjacentHTML('beforeend', '<label>Email <input id="em"></label><label><input id="ok" type="checkbox" required>I accept the privacy notice</label><label><input id="sms" type="checkbox">I agree to text messages</label>'); }, 900);
</script></body></html>"#;

#[tokio::test]
async fn waits_for_a_form_the_page_builds_after_it_loads() {
    let Some(exe) = browser() else { return };
    let _turn = TURNS.acquire().await.unwrap();
    let dir = std::env::temp_dir().join(format!("ceevee-chrome-late-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut d = ChromeDriver::launch(&exe, &dir.join("profile"), true)
        .await
        .unwrap();
    let mut a = Answers {
        first_name: "Ada".into(),
        email: "ada@example.com".into(),
        ..Answers::default()
    };
    a.saved
        .insert("agree_privacy".into(), "Accept it for me".into());
    let report = fill_application(&mut d, &serve(LATE), &a).await.unwrap();
    assert_eq!(report.filled.len(), 3, "{report:?}");
    let ticked = d
        .evaluate_for_test("JSON.stringify([ok.checked, sms.checked])")
        .await
        .unwrap();
    assert_eq!(ticked, "[true,false]");
    d.close().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Dropdowns built by script, as on Greenhouse: a text box whose choices exist only while it is open,
/// and which opens when the mouse button comes up.
const DROPDOWNS: &str = r##"<!doctype html><html><body>
<div class="box"><label for="auth">Are you authorized to work here?*</label>
  <div class="control"><span class="shown">Select...</span><input id="auth" role="combobox" aria-required="true" data-choices="Yes|No"><input required tabindex="-1" aria-hidden="true"></div></div>
<div class="box"><label for="vet">Veteran Status</label>
  <div class="control"><span class="shown">Select...</span><input id="vet" role="combobox" data-choices="I am a protected veteran|I don't wish to answer"></div></div>
<div class="box"><label for="dis">Disability Status</label>
  <div class="control"><span class="shown">Select...</span><input id="dis" role="combobox" data-choices="Yes|No" data-broken></div></div>
<div role="group" aria-labelledby="up"><div id="up">Resume/CV*</div><label for="cv">Attach</label><input id="cv" type="file" style="width:1px"></div>
<div class="box"><label for="city">Location (City)*</label>
  <div class="control"><span class="shown"></span><input id="city" role="combobox" aria-autocomplete="list" aria-required="true" data-choices=""></div></div>
<div class="box"><label for="country">Country*</label>
  <div class="control"><span class="shown"></span><input id="country" role="combobox" data-choices="United Kingdom +44|United States +1" data-code></div></div>
<div class="box"><label for="loc">Current location</label>
  <div class="control"><span class="shown"></span><input id="loc" role="combobox" aria-autocomplete="list" data-choices="" data-search="East Boston, Massachusetts, United States|Boston, Massachusetts, United States"></div></div>
<script>
  for (const el of document.querySelectorAll('[role=combobox]')) {
    const shut = () => { document.getElementById(el.id + '-list')?.remove(); el.removeAttribute('aria-controls'); };
    el.addEventListener('blur', shut);
    if (el.dataset.search) el.addEventListener('input', () => {
      shut();
      el.dataset.choices = el.value === 'Boston, Massachusetts' ? el.dataset.search : '';
      setTimeout(open, 200);
    });
    const open = () => {
      if (el.getAttribute('aria-controls') || !el.dataset.choices) return;
      const list = document.createElement('div');
      list.id = el.id + '-list';
      for (const c of el.dataset.choices.split('|')) {
        const o = document.createElement('div');
        o.setAttribute('role', 'option');
        o.textContent = c;
        o.onclick = () => { if (!('broken' in el.dataset)) el.parentElement.querySelector('.shown').textContent = 'code' in el.dataset ? c.split(' ').pop() : c; el.value = ''; shut(); };
        list.append(o);
      }
      document.body.append(list);
      el.setAttribute('aria-controls', list.id);
    };
    el.parentElement.addEventListener('mouseup', open);
  }
</script></body></html>"##;

#[tokio::test]
async fn picks_from_dropdowns_built_by_script_and_never_types_into_them() {
    let Some(exe) = browser() else { return };
    let _turn = TURNS.acquire().await.unwrap();
    let dir = std::env::temp_dir().join(format!("ceevee-chrome-drop-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut d = ChromeDriver::launch(&exe, &dir.join("profile"), true)
        .await
        .unwrap();
    let resume = dir.join("resume.pdf");
    std::fs::write(&resume, b"%PDF-1.4 test").unwrap();
    let mut a = Answers {
        resume_pdf: Some(resume.display().to_string()),
        city: "Boston".into(),
        state: "Massachusetts".into(),
        country: "United States".into(),
        ..Answers::default()
    };
    for (question, answer) in [
        ("authorized to work", "Yes"),
        ("veteran", "Prefer not to answer"),
        ("disability", "No"),
    ] {
        a.saved.insert(question.into(), answer.into());
    }
    let report = fill_application(&mut d, &serve(DROPDOWNS), &a)
        .await
        .unwrap();
    let filled: Vec<_> = report.filled.iter().map(|f| f.label.as_str()).collect();
    // The upload button says only "Attach"; what to attach is on the group around it.
    let want = [
        "Are you authorized to work here?",
        "Veteran Status",
        "Resume/CV",
        "Country",
        "Current location",
    ];
    assert_eq!(filled, want, "{report:?}");
    // One did not show the choice, and one city list found nothing: both are for the person.
    assert_eq!(
        report.missing_required(),
        ["Disability Status", "Location (City)"]
    );
    let page = d
        .evaluate_for_test(
            "JSON.stringify([...document.querySelectorAll('.control')].map((c) => c.textContent.trim() + '|' + c.querySelector('input').value))",
        )
        .await
        .unwrap();
    assert_eq!(
        page,
        r#"["Yes|","I don't wish to answer|","Select...|","|","+1|","Boston, Massachusetts, United States|"]"#
    );
    d.close().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}

/// Several forms are open at once when the person starts several applications. Closing one must not
/// take the others with it, and a browser the person closed must not stop the next form.
#[tokio::test]
async fn forms_open_side_by_side_in_one_browser() {
    let Some(exe) = browser() else { return };
    let _turn = TURNS.acquire().await.unwrap();
    let dir = std::env::temp_dir().join(format!("ceevee-chrome-shared-{}", std::process::id()));
    let url = serve(FORM);
    let mut first = ChromeDriver::launch(&exe, &dir, true).await.unwrap();
    let mut second = ChromeDriver::launch(&exe, &dir, true).await.unwrap();
    first.goto(&url).await.unwrap();
    second.goto(&url).await.unwrap();
    first.close().await.unwrap();
    assert_eq!(second.fields().await.unwrap().len(), 6);
    second.close().await.unwrap();

    let mut third = ChromeDriver::launch(&exe, &dir, true).await.unwrap();
    third.goto(&url).await.unwrap();
    assert_eq!(third.fields().await.unwrap().len(), 6);
    third.close().await.unwrap();
    let _ = std::fs::remove_dir_all(&dir);
}
