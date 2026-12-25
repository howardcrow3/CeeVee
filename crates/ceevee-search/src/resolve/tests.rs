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

#[tokio::test]
async fn watched_companies_without_a_board_are_looked_up_later_from_any_source() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    // As the Gmail scan does it: watched, no board lookup.
    let c = crate::companies::watch(&db, "Acme Corp").await.unwrap();
    sqlx::query(
        "UPDATE company SET email_domains = '[\"gmail.com\",\"mail.acme.com\"]' WHERE id = ?",
    )
    .bind(c.id)
    .execute(db.pool())
    .await
    .unwrap();
    let mut m = HashMap::new();
    m.insert(
        "https://mail.acme.com".to_string(),
        r#"<a href="https://acme.wd5.myworkdayjobs.com/External">Careers</a>"#.to_string(),
    );
    m.insert(
        "https://acme.wd5.myworkdayjobs.com/wday/cxs/acme/External/jobs".to_string(),
        r#"{"total":0,"jobPostings":[]}"#.to_string(),
    );
    let f = Fake(m);
    let now = "2026-12-14T06:00:00Z";
    let found = resolve_pending(&db, &f, now, false).await.unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].ats.as_deref(), Some("workday"));
}

#[tokio::test]
async fn a_failed_lookup_is_retried_after_a_few_hours_not_every_time() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    crate::companies::watch(&db, "Nowhere Ltd").await.unwrap();
    let nothing = Fake(HashMap::new());
    let t0 = "2026-12-14T06:00:00Z";
    resolve_pending(&db, &nothing, t0, false).await.unwrap();

    // Its board appears; an hour later nothing is tried, six hours later it is.
    let mut m = HashMap::new();
    m.insert(
        "https://api.lever.co/v0/postings/nowhere?mode=json".to_string(),
        "[]".to_string(),
    );
    let later = Fake(m);
    let soon = resolve_pending(&db, &later, "2026-12-14T07:00:00Z", false)
        .await
        .unwrap();
    assert!(soon.is_empty());
    let retry = resolve_pending(&db, &later, "2026-12-14T12:30:00Z", false)
        .await
        .unwrap();
    assert_eq!(retry.len(), 1);
    assert_eq!(retry[0].ats.as_deref(), Some("lever"));
}

#[tokio::test]
async fn unwatched_and_already_found_companies_are_left_alone() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    crate::companies::find_or_create(&db, "Quiet Co")
        .await
        .unwrap();
    let done = crate::companies::watch(&db, "Done Co").await.unwrap();
    crate::companies::set_board(&db, done.id, Some((BoardKind::Lever, "done")))
        .await
        .unwrap();
    let found = resolve_pending(&db, &Fake(HashMap::new()), "2026-12-14T06:00:00Z", true)
        .await
        .unwrap();
    assert!(found.is_empty());
}

#[tokio::test]
async fn a_pasted_careers_page_is_followed_to_its_board() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let mut m = HashMap::new();
    m.insert(
        "https://careers.acme.com/".to_string(),
        r#"<a href="https://jobs.ashbyhq.com/acme">Open roles</a>"#.to_string(),
    );
    m.insert(
        "https://api.ashbyhq.com/posting-api/job-board/acme".to_string(),
        r#"{"jobs":[]}"#.to_string(),
    );
    let a = add_watched(&db, &Fake(m), "Acme", Some("https://careers.acme.com/"))
        .await
        .unwrap();
    assert_eq!(a.company.ats.as_deref(), Some("ashby"));
}

#[test]
fn reads_links_of_the_other_board_systems() {
    let cases = [
        (
            "https://jobs.smartrecruiters.com/Bosch/74399-engineer",
            BoardKind::SmartRecruiters,
            "Bosch",
        ),
        (
            "https://careers.smartrecruiters.com/Visa",
            BoardKind::SmartRecruiters,
            "Visa",
        ),
        (
            "https://apply.workable.com/acme/j/ABC123/",
            BoardKind::Workable,
            "acme",
        ),
        (
            "https://acme.recruitee.com/o/chef",
            BoardKind::Recruitee,
            "acme",
        ),
        (
            "https://acme.bamboohr.com/careers/12",
            BoardKind::Bamboohr,
            "acme",
        ),
        (
            "https://acme.breezy.hr/p/1-barista",
            BoardKind::Breezy,
            "acme",
        ),
        (
            "https://acme.pinpointhq.com/en/postings/x",
            BoardKind::Pinpoint,
            "acme",
        ),
        (
            "https://ats.rippling.com/acme/jobs",
            BoardKind::Rippling,
            "acme",
        ),
        (
            "https://ats.rippling.com/en-GB/acme/jobs",
            BoardKind::Rippling,
            "acme",
        ),
    ];
    for (url, kind, token) in cases {
        assert_eq!(
            board_from_url(url),
            Some((kind, token.to_string())),
            "{url}"
        );
    }
    // Shared hosts and API addresses are not a company's board.
    assert_eq!(board_from_url("https://www.bamboohr.com/careers"), None);
    assert_eq!(board_from_url("https://apply.workable.com/api/v1/x"), None);
    assert_eq!(board_from_url("https://api.recruitee.com/x"), None);
}

#[tokio::test]
async fn a_careers_link_nothing_can_read_is_kept_for_browser_capture() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let link = "https://careers-acme.icims.com/jobs/search";
    let a = add_watched(&db, &Fake(HashMap::new()), "Acme", Some(link))
        .await
        .unwrap();
    assert!(a.board.is_none());
    assert_eq!(
        crate::companies::careers_url(&db, a.company.id)
            .await
            .unwrap()
            .as_deref(),
        Some(link)
    );
}

#[tokio::test]
async fn a_company_in_the_directory_is_found_without_its_website() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let mut m = HashMap::new();
    m.insert(
        "https://nvidia.wd5.myworkdayjobs.com/wday/cxs/nvidia/NVIDIAExternalCareerSite/jobs"
            .to_string(),
        r#"{"total":0,"jobPostings":[]}"#.to_string(),
    );
    let a = add_watched(&db, &Fake(m), "NVIDIA", None).await.unwrap();
    assert_eq!(a.company.ats.as_deref(), Some("workday"));
    assert_eq!(
        a.company.board_token.as_deref(),
        Some("nvidia:5:NVIDIAExternalCareerSite")
    );
}

#[tokio::test]
async fn a_stale_directory_entry_falls_through_to_the_other_routes() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    // The directory lists NVIDIA's Workday board, which no longer answers; its Greenhouse name does.
    let mut m = HashMap::new();
    m.insert(
        "https://boards-api.greenhouse.io/v1/boards/nvidia/jobs?content=true".to_string(),
        r#"{"jobs":[]}"#.to_string(),
    );
    let a = add_watched(&db, &Fake(m), "NVIDIA", None).await.unwrap();
    assert_eq!(a.company.ats.as_deref(), Some("greenhouse"));
}

#[test]
fn reads_every_address_a_board_uses() {
    for (url, kind, token) in [
        (
            "https://job-boards.eu.greenhouse.io/zenrows/jobs/1",
            BoardKind::Greenhouse,
            "zenrows",
        ),
        (
            "https://boards.greenhouse.io/embed/job_app?token=1&for=acme",
            BoardKind::Greenhouse,
            "acme",
        ),
        (
            "https://job-boards.greenhouse.io/embed/job_board?for=acme#x",
            BoardKind::Greenhouse,
            "acme",
        ),
        (
            "https://jobs.eu.lever.co/prima/1/apply",
            BoardKind::Lever,
            "eu:prima",
        ),
        (
            "https://wd5.myworkdaysite.com/en-US/recruiting/acme/Careers/job/1",
            BoardKind::Workday,
            "acme:5:Careers",
        ),
        (
            "https://wd5.myworkdaysite.com/recruiting/acme/Careers",
            BoardKind::Workday,
            "acme:5:Careers",
        ),
        (
            "https://jobs.smartrecruiters.com/oneclick-ui/company/Acme/publication/1",
            BoardKind::SmartRecruiters,
            "Acme",
        ),
        (
            "https://ats.us1.rippling.com/acme/jobs/1",
            BoardKind::Rippling,
            "acme",
        ),
        (
            "https://apply.workable.com/acme/j/1/apply",
            BoardKind::Workable,
            "acme",
        ),
        (
            "https://acme.workable.com/jobs/1",
            BoardKind::Workable,
            "acme",
        ),
        (
            "https://acme.jobs.personio.com/job/1",
            BoardKind::Personio,
            "acme",
        ),
    ] {
        assert_eq!(board_from_url(url), Some((kind, token.into())), "{url}");
    }
    // Pages that belong to the job system, not to one company.
    for url in [
        "https://jobs.workable.com/search?query=x",
        "https://my.greenhouse.io/dashboard",
        "https://boards.greenhouse.io/embed/job_app?token=1",
        "https://wd5.myworkdaysite.com/other/acme/Careers",
    ] {
        assert_eq!(board_from_url(url), None, "{url}");
    }
}

#[tokio::test]
async fn a_european_lever_board_is_read_from_its_own_servers() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let m = HashMap::from([(
        "https://api.eu.lever.co/v0/postings/prima?mode=json".to_string(),
        r#"[{"text":"PM","hostedUrl":"https://jobs.eu.lever.co/prima/1"}]"#.to_string(),
    )]);
    let a = add_watched(&db, &Fake(m), "https://jobs.eu.lever.co/prima", None)
        .await
        .unwrap();
    assert_eq!(a.company.name, "Prima");
    assert_eq!(a.company.board_token.as_deref(), Some("eu:prima"));
}

#[test]
fn gem_and_oracle_links_are_recognised() {
    assert_eq!(
        board_from_url("https://jobs.gem.com/acme/am9icG9zdDoxt66p"),
        Some((BoardKind::Gem, "acme".to_string()))
    );
    assert_eq!(
        board_from_url(
            "https://acme.fa.us2.oraclecloud.com/hcmUI/CandidateExperience/en/sites/CX_1001/jobs?mode=location"
        ),
        Some((
            BoardKind::Oracle,
            "acme.fa.us2.oraclecloud.com:CX_1001".to_string()
        ))
    );
    assert_eq!(
        board_from_url("https://acme.fa.us2.oraclecloud.com/hcmUI/CandidateExperience/en/sites/"),
        None
    );
    assert_eq!(
        board_from_url("https://acme.oraclecloud.com/other/page"),
        None
    );
}
