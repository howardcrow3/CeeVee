use super::*;
use crate::batch::{Checked, Question};
use ceevee_docs::store;
use ceevee_search::postings::{ingest, Ingest, NewPosting};
use ceevee_search::tracking;

const NOW: &str = "2026-12-01T09:00:00Z";

#[tokio::test]
async fn shows_the_job_its_answers_and_the_letter_as_it_is_now() {
    let db = Db::open_in_memory().await.unwrap();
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
    let Ingest::New(job) = ingest(&db, &p, NOW).await.unwrap() else {
        panic!("not new")
    };
    let app = tracking::NewApplication {
        posting_id: Some(job),
        company_id: None,
        category_id: None,
    };
    let app = tracking::create(&db, &app, NOW).await.unwrap().id;
    let kind = DocKind::CoverLetter;
    let letter = store::create(&db, kind, "Letter", Some(app), None, "Dear Acme", "drafted")
        .await
        .unwrap();
    batch::add(&db, &[job], NOW).await.unwrap();
    let v = view(&db).await.unwrap();
    assert_eq!((v.per_day, v.company_days, v.paused), (10, 30, false));
    assert_eq!(v.items[0].state, "queued");
    assert!(v.items[0].documents.is_empty(), "not read yet");

    let i = batch::next_to_check(&db).await.unwrap().unwrap();
    let c = Checked {
        questions: vec![Question {
            label: "Why us?".into(),
            required: true,
            options: vec![],
            several: false,
            agreement: false,
            answer: "Maps.".into(),
            unsupported: vec!["Maps".into()],
            author: Author::Drafted,
        }],
        ..Checked::default()
    };
    batch::checked(&db, i.id, &c).await.unwrap();
    store::add_version(&db, letter, "Dear Acme team", "edited by you", None)
        .await
        .unwrap();
    let line = view(&db).await.unwrap().items.remove(0);
    assert_eq!(
        (line.title.as_str(), line.company.as_str()),
        ("Analyst", "Acme")
    );
    assert_eq!(line.documents[0].text, "Dear Acme team");
    assert!(line.questions[0].drafted && !line.maybe_sent);
}
