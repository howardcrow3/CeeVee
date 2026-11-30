use super::*;
use std::collections::HashMap;

struct Fake(HashMap<String, String>);
impl Fetcher for Fake {
    fn get(&self, url: String) -> sources::FetchFuture {
        let r = self.0.get(&url).cloned();
        Box::pin(async move { r.ok_or_else(|| ceevee_core::Error::Other("404".into())) })
    }
    fn post_json(&self, url: String, _body: String) -> sources::FetchFuture {
        self.get(url)
    }
}

#[test]
fn reads_board_links() {
    assert_eq!(
        board_from_url("https://boards.greenhouse.io/stripe/jobs/123"),
        Some((BoardKind::Greenhouse, "stripe".into()))
    );
    assert_eq!(
        board_from_url("jobs.lever.co/palantir"),
        Some((BoardKind::Lever, "palantir".into()))
    );
    assert_eq!(
        board_from_url("https://jobs.ashbyhq.com/ramp?x=1"),
        Some((BoardKind::Ashby, "ramp".into()))
    );
    assert_eq!(
        board_from_url("https://acme.wd5.myworkdayjobs.com/en-US/External/job/NY/x_1"),
        Some((BoardKind::Workday, "acme:5:External".into()))
    );
    assert_eq!(
        board_from_url("https://acme.wd1.myworkdayjobs.com/Careers"),
        Some((BoardKind::Workday, "acme:1:Careers".into()))
    );
    assert_eq!(board_from_url("https://example.com/careers"), None);
    assert_eq!(board_from_url("https://jobs.lever.co/"), None);
}

#[test]
fn slugs_drop_suffixes_and_punctuation() {
    assert_eq!(
        slugs("Scale AI, Inc."),
        vec!["scaleai", "scale-ai", "scale"]
    );
    assert_eq!(slugs("Stripe"), vec!["stripe"]);
}

#[tokio::test]
async fn finds_a_board_by_name_on_any_supported_system() {
    let mut m = HashMap::new();
    m.insert(
        "https://api.ashbyhq.com/posting-api/job-board/ramp".to_string(),
        r#"{"jobs":[{"title":"PM","jobUrl":"https://jobs.ashbyhq.com/ramp/1"}]}"#.to_string(),
    );
    let b = resolve(&Fake(m), "Ramp", "Ramp").await.unwrap();
    assert_eq!((b.kind, b.token.as_str()), (BoardKind::Ashby, "ramp"));
}

#[tokio::test]
async fn gives_up_quietly() {
    assert!(resolve(&Fake(HashMap::new()), "Nope", "Nope")
        .await
        .is_none());
    assert!(is_workday(
        "https://acme.wd5.myworkdayjobs.com/en-US/External"
    ));
}

#[tokio::test]
async fn adding_a_company_watches_it_and_saves_its_board() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let mut m = HashMap::new();
    m.insert(
        "https://boards-api.greenhouse.io/v1/boards/stripe/jobs?content=true".to_string(),
        r#"{"jobs":[]}"#.to_string(),
    );
    let a = add_watched(&db, &Fake(m), "Stripe", None).await.unwrap();
    assert_eq!(a.company.status, crate::companies::Status::Watchlist);
    assert_eq!(a.company.ats.as_deref(), Some("greenhouse"));
    assert_eq!(a.company.board_token.as_deref(), Some("stripe"));
    assert!(a.note.is_none());
}

#[tokio::test]
async fn a_pasted_link_alone_is_enough() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let mut m = HashMap::new();
    m.insert(
        "https://api.lever.co/v0/postings/scale-ai?mode=json".to_string(),
        "[]".to_string(),
    );
    let a = add_watched(&db, &Fake(m), "https://jobs.lever.co/scale-ai", None)
        .await
        .unwrap();
    assert_eq!(a.company.name, "Scale Ai");
    assert_eq!(a.company.ats.as_deref(), Some("lever"));
}

#[tokio::test]
async fn an_unknown_board_still_adds_the_company_and_says_so() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let a = add_watched(&db, &Fake(HashMap::new()), "Acme", None)
        .await
        .unwrap();
    assert_eq!(a.company.status, crate::companies::Status::Watchlist);
    assert!(a.board.is_none());
    assert!(a.note.unwrap().contains("could not find"));
    let w = add_watched(
        &db,
        &Fake(HashMap::new()),
        "Initech",
        Some("https://initech.wd5.myworkdayjobs.com/External"),
    )
    .await
    .unwrap();
    assert!(w.note.unwrap().contains("Workday"));
}

#[tokio::test]
async fn a_workday_link_is_read_and_saved() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let mut m = HashMap::new();
    m.insert(
        "https://initech.wd5.myworkdayjobs.com/wday/cxs/initech/External/jobs".to_string(),
        r#"{"total":1,"jobPostings":[{"title":"Analyst","externalPath":"/job/NY/Analyst_R1","locationsText":"New York"}]}"#.to_string(),
    );
    let a = add_watched(
        &db,
        &Fake(m),
        "Initech",
        Some("https://initech.wd5.myworkdayjobs.com/en-US/External"),
    )
    .await
    .unwrap();
    assert_eq!(a.company.ats.as_deref(), Some("workday"));
    assert_eq!(a.company.board_token.as_deref(), Some("initech:5:External"));
    assert!(a.note.is_none());
}
