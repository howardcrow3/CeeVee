use std::sync::atomic::AtomicBool;
use std::time::Duration;

use super::*;
use crate::batch::{self, Next, State};
use ceevee_ai::{GenerateRequest, LlmBackend};
use ceevee_apply::engine::{FormField, Input};
use ceevee_core::Error;
use ceevee_docs::store::{self, DocKind};
use ceevee_profile::repo::{set_basics, Basics};
use ceevee_search::postings::{ingest, Ingest, NewPosting};

const NOW: &str = "2026-12-01T09:00:00Z";

/// A page with a form. Pressing Submit shows `after`, or fails when it is empty.
struct Page {
    fields: Vec<FormField>,
    text: String,
    after: String,
    filled: Vec<(String, String)>,
    pressed: bool,
    offline: bool,
}

impl BrowserDriver for Page {
    async fn goto(&mut self, _: &str) -> Result<()> {
        if self.offline {
            return Err(Error::Other("no internet".into()));
        }
        Ok(())
    }
    async fn current_url(&mut self) -> Result<String> {
        Ok("https://boards.greenhouse.io/acme/jobs/7".into())
    }
    async fn page_text(&mut self) -> Result<String> {
        Ok(self.text.clone())
    }
    async fn fields(&mut self) -> Result<Vec<FormField>> {
        Ok(self.fields.clone())
    }
    async fn fill(&mut self, id: &str, value: &str) -> Result<bool> {
        self.filled.push((id.into(), value.into()));
        Ok(true)
    }
    async fn upload(&mut self, _: &str, _: &str) -> Result<()> {
        Ok(())
    }
    async fn click_submit(&mut self) -> Result<bool> {
        self.pressed = true;
        if self.after.is_empty() {
            return Err(Error::Other("the window closed".into()));
        }
        self.text = self.after.clone();
        Ok(true)
    }
}

fn field(id: &str, label: &str, input: Input) -> FormField {
    FormField {
        id: id.into(),
        label: label.into(),
        input,
        required: true,
    }
}

fn page(more: Vec<FormField>) -> Page {
    let mut fields = vec![
        field("n", "Full name", Input::Text),
        field("cv", "Resume", Input::File),
    ];
    fields.extend(more);
    Page {
        fields,
        text: "Apply for Analyst".into(),
        after: "Thank you for applying".into(),
        filled: vec![],
        pressed: false,
        offline: false,
    }
}

struct Model(&'static str);
impl LlmBackend for Model {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn unload(&mut self) {}
    fn is_loaded(&self) -> bool {
        true
    }
    fn generate(
        &mut self,
        _: &GenerateRequest,
        _: &AtomicBool,
        _: &mut dyn FnMut(&str),
    ) -> Result<String> {
        Ok(json!({"known": true, "answer": self.0}).to_string())
    }
}

async fn setup() -> (Db, i64, tempfile::TempDir) {
    let db = Db::open_in_memory().await.unwrap();
    let basics = Basics {
        full_name: "Ada Lovelace".into(),
        ..Basics::default()
    };
    set_basics(&db, &basics).await.unwrap();
    let cv = r#"{"basics":{"name":"Ada Lovelace"}}"#;
    store::create(&db, DocKind::BaseResume, "Base", None, None, cv, "test")
        .await
        .unwrap();
    let p = NewPosting {
        source: "greenhouse".into(),
        url: "https://boards.greenhouse.io/acme/jobs/7".into(),
        company: "Acme".into(),
        title: "Analyst".into(),
        location: None,
        level: None,
        pay: None,
        body: None,
    };
    let Ingest::New(id) = ingest(&db, &p, NOW).await.unwrap() else {
        panic!("not new")
    };
    (db, id, tempfile::tempdir().unwrap())
}

/// Read the form, answer what is open with `answer`, approve, and start sending.
async fn approved(db: &Db, posting: i64, dir: &Path, page: &mut Page, answer: &str) -> Item {
    batch::add(db, &[posting], NOW).await.unwrap();
    let i = batch::next_to_check(db).await.unwrap().unwrap();
    let c = check_one(db, page, None, &i, dir).await.unwrap();
    assert!(page.filled.is_empty(), "reading a form types nothing");
    batch::checked(db, i.id, &c).await.unwrap();
    for (at, q) in c.questions.iter().enumerate() {
        if q.open() {
            batch::set_answer(db, i.id, at, answer).await.unwrap();
        }
    }
    batch::approve(db, &[i.id], NOW).await.unwrap();
    match batch::next_to_send(db, NOW).await.unwrap() {
        Next::Send(i) => *i,
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn sends_what_was_approved_and_moves_the_job_to_sent() {
    let (db, id, dir) = setup().await;
    let mut p = page(vec![field("w", "Why Acme?", Input::Textarea)]);
    let item = approved(&db, id, dir.path(), &mut p, "I like maps.").await;
    let end = send_one(&db, &mut p, &item, dir.path()).await;
    assert_eq!(end, End::Sent);
    let put = |a: &str, b: &str| (a.to_string(), b.to_string());
    assert_eq!(
        p.filled,
        [put("n", "Ada Lovelace"), put("w", "I like maps.")]
    );
    batch::finished(&db, item.id, &end).await.unwrap();
    assert_eq!(batch::get(&db, item.id).await.unwrap().state, State::Sent);
    let apps = tracking::list(&db, &tracking::Filter::default())
        .await
        .unwrap();
    assert_eq!(apps[0].status, tracking::Status::Sent);
    let kept = record::list_for_posting(&db, id).await.unwrap();
    assert_eq!(kept[0].filled[2]["value"], "I like maps.");
}

#[tokio::test]
async fn a_form_that_changed_after_approval_is_not_sent() {
    let (db, id, dir) = setup().await;
    let mut p = page(vec![]);
    let item = approved(&db, id, dir.path(), &mut p, "").await;
    p.fields
        .push(field("s", "Do you need sponsorship?", Input::Text));
    let end = send_one(&db, &mut p, &item, dir.path()).await;
    assert!(
        matches!(&end, End::Stopped(w) if w.contains("sponsorship")),
        "{end:?}"
    );
    assert!(!p.pressed);
}

#[tokio::test]
async fn a_resume_that_changed_after_approval_is_not_sent() {
    let (db, id, dir) = setup().await;
    let mut p = page(vec![]);
    let item = approved(&db, id, dir.path(), &mut p, "").await;
    let cv = r#"{"basics":{"name":"Ada King"}}"#;
    store::create(&db, DocKind::BaseResume, "New", None, None, cv, "test")
        .await
        .unwrap();
    let end = send_one(&db, &mut p, &item, dir.path()).await;
    assert!(
        matches!(&end, End::Stopped(w) if w.contains("changed")),
        "{end:?}"
    );
    assert!(!p.pressed);
}

#[tokio::test]
async fn once_submit_was_pressed_anything_unclear_is_never_sent_again() {
    for after in ["Please wait", ""] {
        let (db, id, dir) = setup().await;
        let mut p = page(vec![]);
        p.after = after.into();
        let item = approved(&db, id, dir.path(), &mut p, "").await;
        let end = send_one(&db, &mut p, &item, dir.path()).await;
        assert!(matches!(end, End::Unsure(_)), "{after}: {end:?}");
        batch::finished(&db, item.id, &end).await.unwrap();
        let again = batch::add(&db, &[id], NOW).await.unwrap();
        assert_eq!(again.len(), 1, "{after}");
    }
}

#[tokio::test]
async fn written_questions_are_drafted_and_agreements_never_are() {
    let (db, id, dir) = setup().await;
    batch::add(&db, &[id], NOW).await.unwrap();
    let i = batch::next_to_check(&db).await.unwrap().unwrap();
    let mut p = page(vec![
        field("w", "Why Acme?", Input::Textarea),
        field(
            "a",
            "Agreement to Arbitrate",
            Input::Select(vec!["I agree".into()]),
        ),
        field("s", "Salary expectations?", Input::Textarea),
    ]);
    let w = ModelWorker::spawn(Model("I ran 12 depots."), Duration::from_secs(60));
    let c = check_one(&db, &mut p, Some(&w), &i, dir.path())
        .await
        .unwrap();
    let got: Vec<_> = c
        .questions
        .iter()
        .map(|q| (q.answer.as_str(), q.author, q.agreement))
        .collect();
    assert_eq!(
        got,
        [
            ("I ran 12 depots.", Author::Drafted, false),
            ("", Author::Saved, true),
            ("", Author::Saved, false),
        ]
    );
    assert_eq!(c.questions[0].unsupported, ["12"]);
}

#[tokio::test]
async fn says_why_a_form_cannot_be_prepared() {
    let (db, id, dir) = setup().await;
    batch::add(&db, &[id], NOW).await.unwrap();
    let i = batch::next_to_check(&db).await.unwrap().unwrap();
    let boxes = vec![field("b", "LinkedIn", Input::Checkbox)];
    let bare = vec![field("k", "Acknowledge", Input::Checkbox)];
    let extra = vec![field("t", "Transcript", Input::File)];
    let mut gone = page(vec![]);
    gone.fields.clear();
    let mut offline = page(vec![]);
    offline.offline = true;
    for (mut p, want, again) in [
        (page(boxes), "tick boxes", false),
        (page(bare), "could not read", false),
        (page(extra), "Transcript", false),
        (gone, "could not find the form", false),
        (offline, "no internet", true),
    ] {
        let e = check_one(&db, &mut p, None, &i, dir.path())
            .await
            .unwrap_err();
        assert!(e.why.contains(want), "{e:?}");
        assert_eq!(e.again, again, "{want}");
    }
}

#[tokio::test]
async fn an_edit_made_before_approving_is_what_gets_sent() {
    let (db, id, dir) = setup().await;
    let mut p = page(vec![]);
    batch::add(&db, &[id], NOW).await.unwrap();
    let i = batch::next_to_check(&db).await.unwrap().unwrap();
    let c = check_one(&db, &mut p, None, &i, dir.path()).await.unwrap();
    batch::checked(&db, i.id, &c).await.unwrap();
    let cv = r#"{"basics":{"name":"Ada King"}}"#;
    store::create(&db, DocKind::BaseResume, "New", None, None, cv, "test")
        .await
        .unwrap();
    let i = batch::get(&db, i.id).await.unwrap();
    refresh_documents(&db, &i, dir.path()).await.unwrap();
    batch::approve(&db, &[i.id], NOW).await.unwrap();
    let Next::Send(i) = batch::next_to_send(&db, NOW).await.unwrap() else {
        panic!("nothing to send")
    };
    assert_eq!(send_one(&db, &mut p, &i, dir.path()).await, End::Sent);
}
