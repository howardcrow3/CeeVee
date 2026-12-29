use super::*;
use ceevee_search::postings::{ingest, Ingest, NewPosting};
use ceevee_search::tracking;

const DAY1: &str = "2026-12-01T09:00:00Z";

async fn db() -> Db {
    Db::open_in_memory().await.unwrap()
}

async fn job(db: &Db, n: i64, company: &str, title: &str) -> i64 {
    let p = NewPosting {
        source: "greenhouse".into(),
        url: format!("https://boards.greenhouse.io/acme/jobs/{n}"),
        company: company.into(),
        title: title.into(),
        location: Some(format!("Town {n}")),
        level: None,
        pay: None,
        body: None,
    };
    match ingest(db, &p, DAY1).await.unwrap() {
        Ingest::New(id) => id,
        other => panic!("{other:?}"),
    }
}

fn question(answer: &str) -> Question {
    Question {
        label: "Why us?".into(),
        required: true,
        options: vec![],
        several: false,
        agreement: false,
        answer: answer.into(),
        unsupported: vec![],
        author: Author::Drafted,
    }
}

/// Add jobs and take them through reading, each with one answered question.
async fn ready(db: &Db, postings: &[i64]) -> Vec<i64> {
    assert_eq!(add(db, postings, DAY1).await.unwrap(), []);
    let mut ids = vec![];
    while let Some(i) = next_to_check(db).await.unwrap() {
        let c = Checked {
            questions: vec![question("Because.")],
            ..Checked::default()
        };
        checked(db, i.id, &c).await.unwrap();
        ids.push(i.id);
    }
    ids
}

async fn send(db: &Db, now: &str) -> Next {
    let n = next_to_send(db, now).await.unwrap();
    if let Next::Send(i) = &n {
        finished(db, i.id, &End::Sent).await.unwrap();
    }
    n
}

#[tokio::test]
async fn nothing_is_sent_before_the_person_approves_it() {
    let db = db().await;
    let a = job(&db, 1, "Acme", "Analyst").await;
    let ids = ready(&db, &[a]).await;
    assert_eq!(send(&db, DAY1).await, Next::Nothing);
    approve(&db, &ids, DAY1).await.unwrap();
    assert!(matches!(send(&db, DAY1).await, Next::Send(i) if i.posting_id == a));
    assert_eq!(get(&db, ids[0]).await.unwrap().state, State::Sent);
    assert_eq!(send(&db, DAY1).await, Next::Nothing);
}

#[tokio::test]
async fn an_open_question_stops_the_whole_approval() {
    let db = db().await;
    let (a, b) = (
        job(&db, 1, "Acme", "Analyst").await,
        job(&db, 2, "Globex", "Analyst").await,
    );
    let ids = ready(&db, &[a, b]).await;
    set_answer(&db, ids[1], 0, " ").await.unwrap();
    let e = approve(&db, &ids, DAY1).await.unwrap_err().to_string();
    assert!(e.contains("Why us?"), "{e}");
    assert_eq!(get(&db, ids[0]).await.unwrap().state, State::Review);
}

#[tokio::test]
async fn changing_an_answer_takes_back_the_approval() {
    let db = db().await;
    let a = job(&db, 1, "Acme", "Analyst").await;
    let ids = ready(&db, &[a]).await;
    approve(&db, &ids, DAY1).await.unwrap();
    let i = set_answer(&db, ids[0], 0, "I like maps.").await.unwrap();
    assert_eq!((i.state, i.approved_at), (State::Review, None));
    assert_eq!(i.questions[0].author, Author::Person);
    assert_eq!(send(&db, DAY1).await, Next::Nothing);
    approve(&db, &ids, DAY1).await.unwrap();
    assert!(matches!(send(&db, DAY1).await, Next::Send(_)));
    assert!(set_answer(&db, ids[0], 0, "Too late").await.is_err());
}

#[tokio::test]
async fn an_answer_must_be_one_of_the_choices() {
    let db = db().await;
    let a = job(&db, 1, "Acme", "Analyst").await;
    add(&db, &[a], DAY1).await.unwrap();
    let i = next_to_check(&db).await.unwrap().unwrap();
    let q = Question {
        options: vec!["Yes".into(), "No".into()],
        ..question("")
    };
    let several = Question {
        several: true,
        options: vec!["Dutch".into(), "French".into()],
        ..question("")
    };
    let c = Checked {
        questions: vec![q, several],
        ..Checked::default()
    };
    checked(&db, i.id, &c).await.unwrap();
    assert!(set_answer(&db, i.id, 1, "Dutch\nFrench").await.is_ok());
    assert!(set_answer(&db, i.id, 1, "Dutch\nKlingon").await.is_err());
    assert!(set_answer(&db, i.id, 0, "Yes\nNo").await.is_err());
    assert!(set_answer(&db, i.id, 0, "Maybe").await.is_err());
    assert!(set_answer(&db, i.id, 2, "Yes").await.is_err());
    assert!(set_answer(&db, i.id, 0, "Yes").await.is_ok());
}

#[tokio::test]
async fn one_that_stopped_while_sending_is_never_sent_again() {
    let db = db().await;
    let a = job(&db, 1, "Acme", "Analyst").await;
    let ids = ready(&db, &[a]).await;
    approve(&db, &ids, DAY1).await.unwrap();
    assert!(matches!(
        next_to_send(&db, DAY1).await.unwrap(),
        Next::Send(_)
    ));
    recover(&db).await.unwrap();
    let i = get(&db, ids[0]).await.unwrap();
    assert_eq!(i.state, State::NeedsYou);
    assert!(i.note.unwrap().contains("closed while sending"));
    assert_eq!(send(&db, "2027-12-01T09:00:00Z").await, Next::Nothing);
    assert!(approve(&db, &ids, DAY1).await.is_err());
    let again = add(&db, &[a], DAY1).await.unwrap();
    assert!(again[0].why.contains("already sent"), "{again:?}");
    assert!(remove(&db, ids[0]).await.is_err());
}

#[tokio::test]
async fn one_that_stopped_before_the_button_can_be_added_again() {
    let db = db().await;
    let a = job(&db, 1, "Acme", "Analyst").await;
    let ids = ready(&db, &[a]).await;
    approve(&db, &ids, DAY1).await.unwrap();
    next_to_send(&db, DAY1).await.unwrap();
    let why = End::Stopped("a CAPTCHA is in the way".into());
    finished(&db, ids[0], &why).await.unwrap();
    assert_eq!(get(&db, ids[0]).await.unwrap().state, State::NeedsYou);
    assert_eq!(add(&db, &[a], DAY1).await.unwrap(), []);
    let i = get(&db, ids[0]).await.unwrap();
    assert_eq!((i.state, i.approved_at), (State::Queued, None));
}

#[tokio::test]
async fn a_form_that_does_not_open_is_tried_three_times() {
    let db = db().await;
    let a = job(&db, 1, "Acme", "Analyst").await;
    add(&db, &[a], DAY1).await.unwrap();
    for want in [State::Queued, State::Queued, State::Failed] {
        let i = next_to_check(&db).await.unwrap().unwrap();
        check_failed(&db, i.id, "no internet", true).await.unwrap();
        assert_eq!(get(&db, i.id).await.unwrap().state, want);
    }
    // A sign-in page will not go away by itself.
    add(&db, &[a], DAY1).await.unwrap();
    let i = next_to_check(&db).await.unwrap().unwrap();
    check_failed(&db, i.id, "sign in first", false)
        .await
        .unwrap();
    assert_eq!(get(&db, i.id).await.unwrap().state, State::NeedsYou);
}

#[tokio::test]
async fn a_form_being_read_when_ceevee_closes_is_read_again() {
    let db = db().await;
    let a = job(&db, 1, "Acme", "Analyst").await;
    add(&db, &[a], DAY1).await.unwrap();
    next_to_check(&db).await.unwrap();
    recover(&db).await.unwrap();
    assert!(next_to_check(&db).await.unwrap().is_some());
}

#[tokio::test]
async fn the_daily_number_and_the_pause_hold() {
    let db = db().await;
    let mut jobs = vec![];
    for n in 1..=3 {
        jobs.push(job(&db, n, &format!("Company {n}"), "Analyst").await);
    }
    let ids = ready(&db, &jobs).await;
    approve(&db, &ids, DAY1).await.unwrap();
    let l = Limits {
        per_day: 2,
        company_days: 30,
    };
    set_limits(&db, l).await.unwrap();
    assert!(matches!(send(&db, DAY1).await, Next::Send(_)));
    set_paused(&db, true).await.unwrap();
    assert_eq!(send(&db, DAY1).await, Next::Paused);
    set_paused(&db, false).await.unwrap();
    assert!(matches!(send(&db, DAY1).await, Next::Send(_)));
    assert_eq!(send(&db, "2026-12-02T08:59:00Z").await, Next::DayFull);
    assert!(matches!(
        send(&db, "2026-12-02T09:01:00Z").await,
        Next::Send(_)
    ));
    let too_many = Limits { per_day: 500, ..l };
    assert!(set_limits(&db, too_many).await.is_err());
}

#[tokio::test]
async fn a_company_waits_after_an_application_and_does_not_hold_up_others() {
    let db = db().await;
    let a = job(&db, 1, "Acme", "Analyst").await;
    let b = job(&db, 2, "Acme", "Engineer").await;
    let c = job(&db, 3, "Globex", "Engineer").await;
    let ids = ready(&db, &[a, b, c]).await;
    approve(&db, &ids, DAY1).await.unwrap();
    assert!(matches!(send(&db, DAY1).await, Next::Send(i) if i.posting_id == a));
    assert!(matches!(send(&db, DAY1).await, Next::Send(i) if i.posting_id == c));
    assert_eq!(send(&db, DAY1).await, Next::CompanyWait);
    let later = "2027-01-05T09:00:00Z";
    assert!(matches!(send(&db, later).await, Next::Send(i) if i.posting_id == b));
}

#[tokio::test]
async fn a_job_already_applied_to_is_left_out_under_any_link() {
    let db = db().await;
    let a = job(&db, 1, "Acme", "Analyst").await;
    let copy = job(&db, 2, "Acme", " analyst").await;
    let c = db_company(&db, a).await;
    let new = tracking::NewApplication {
        posting_id: Some(a),
        company_id: c,
        category_id: None,
    };
    let app = tracking::create(&db, &new, DAY1).await.unwrap();
    // A draft is not an application yet.
    assert_eq!(add(&db, &[a], DAY1).await.unwrap(), []);
    let twin = add(&db, &[copy], DAY1).await.unwrap();
    assert_eq!(twin[0].why, "it is already in the list");
    remove(&db, 1).await.unwrap();
    let sent = tracking::Status::Sent;
    tracking::set_status(&db, app.id, sent, tracking::Cause::Manual, DAY1)
        .await
        .unwrap();
    let out = add(&db, &[a, copy], DAY1).await.unwrap();
    assert_eq!(out.len(), 2);
    assert!(out.iter().all(|o| o.why.contains("already applied")));
}

async fn db_company(db: &Db, posting: i64) -> Option<i64> {
    let p = ceevee_search::postings::get(db, posting).await.unwrap();
    p.company_id
}

#[tokio::test]
async fn one_the_person_sent_by_hand_after_approving_is_not_sent_again() {
    let db = db().await;
    let a = job(&db, 1, "Acme", "Analyst").await;
    let ids = ready(&db, &[a]).await;
    approve(&db, &ids, DAY1).await.unwrap();
    let no_wait = Limits {
        company_days: 0,
        ..Limits::default()
    };
    set_limits(&db, no_wait).await.unwrap();
    let new = tracking::NewApplication {
        posting_id: Some(a),
        ..Default::default()
    };
    let app = tracking::create(&db, &new, DAY1).await.unwrap();
    let sent = tracking::Status::Sent;
    tracking::set_status(&db, app.id, sent, tracking::Cause::Manual, DAY1)
        .await
        .unwrap();
    assert_eq!(send(&db, DAY1).await, Next::Nothing);
    assert_eq!(get(&db, ids[0]).await.unwrap().state, State::NeedsYou);
}

#[tokio::test]
async fn one_that_may_have_been_sent_is_only_tried_again_when_the_person_says_so() {
    let db = db().await;
    let a = job(&db, 1, "Acme", "Analyst").await;
    let ids = ready(&db, &[a]).await;
    assert!(retry(&db, ids[0], DAY1).await.is_err(), "it did not stop");
    approve(&db, &ids, DAY1).await.unwrap();
    next_to_send(&db, DAY1).await.unwrap();
    finished(&db, ids[0], &End::Unsure("no answer".into()))
        .await
        .unwrap();
    assert_eq!(add(&db, &[a], DAY1).await.unwrap().len(), 1);
    retry(&db, ids[0], DAY1).await.unwrap();
    let i = get(&db, ids[0]).await.unwrap();
    assert_eq!((i.state, i.attempted_at), (State::Queued, None));
    assert_eq!(i.approved_at, None, "it has to be approved again");
}

#[tokio::test]
async fn one_the_person_finished_by_hand_counts_as_sent() {
    let db = db().await;
    let a = job(&db, 1, "Acme", "Analyst").await;
    add(&db, &[a], DAY1).await.unwrap();
    let i = next_to_check(&db).await.unwrap().unwrap();
    check_failed(&db, i.id, "Sign in first.", false)
        .await
        .unwrap();
    mark_sent(&db, i.id, DAY1).await.unwrap();
    let i = get(&db, i.id).await.unwrap();
    assert_eq!((i.state, i.note), (State::Sent, None));
    assert_eq!(i.attempted_at.as_deref(), Some(DAY1));
    assert!(retry(&db, i.id, DAY1).await.is_err());
}
