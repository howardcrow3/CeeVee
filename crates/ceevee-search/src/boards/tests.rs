use super::*;
use std::collections::HashMap;

struct Fake(HashMap<String, String>);
impl Fetcher for Fake {
    fn get(&self, url: String) -> crate::sources::FetchFuture {
        let r = self.0.get(&url).cloned();
        Box::pin(async move { r.ok_or_else(|| Error::Other("404".into())) })
    }
}

const NOW: &str = "2026-12-14T10:00:00Z";

#[test]
fn domains_are_bare_and_public() {
    assert_eq!(
        site_domain("https://www.indeed.com/jobs?q=nurse&l=Austin").as_deref(),
        Some("indeed.com")
    );
    assert_eq!(
        site_domain("jobs.example.co.uk/x").as_deref(),
        Some("example.co.uk")
    );
    assert_eq!(
        site_domain("https://user:pw@careers.acme.com:8443/a").as_deref(),
        Some("acme.com")
    );
    for bad in [
        "localhost",
        "10.0.0.1",
        "intranet.corp",
        "my notes",
        "nurse jobs",
        "a@b",
        "x.c",
        "",
    ] {
        assert_eq!(site_domain(bad), None, "{bad}");
    }
}

#[test]
fn indeed_and_linkedin_follow_by_email_alert() {
    for (input, name, domain) in [
        (
            "https://www.indeed.com/jobs?q=nurse&l=Austin",
            "Indeed",
            "indeed.com",
        ),
        (
            "linkedin.com/jobs/search/?keywords=pm",
            "LinkedIn",
            "linkedin.com",
        ),
        ("Indeed", "Indeed", "indeed.com"),
        ("linkedin jobs", "LinkedIn", "linkedin.com"),
    ] {
        let p = plan(input);
        assert_eq!(p.method, Method::EmailAlert, "{input}");
        assert_eq!(p.name, name);
        assert_eq!(p.domain.as_deref(), Some(domain));
        assert_eq!(p.steps.len(), 3);
        assert!(p.extension_too);
    }
}

#[test]
fn supported_board_systems_are_read_directly() {
    let p = plan("https://boards.greenhouse.io/stripe/jobs/1");
    assert_eq!(p.method, Method::Direct);
    assert_eq!(p.board, Some((BoardKind::Greenhouse, "stripe".into())));
    assert_eq!(p.domain.as_deref(), Some("greenhouse.io"));
}

#[test]
fn other_sites_and_plain_words_are_unsupported() {
    let p = plan("https://www.dice.com/jobs?q=rust");
    assert_eq!(p.method, Method::Unsupported);
    assert_eq!(p.domain.as_deref(), Some("dice.com"));
    let p = plan("my favourite nurse jobs");
    assert_eq!(p.method, Method::Unsupported);
    assert_eq!(p.domain, None);
}

#[tokio::test]
async fn adding_indeed_follows_it_and_counts_the_request() {
    let db = Db::open_in_memory().await.unwrap();
    let out = add(
        &db,
        &Fake(HashMap::new()),
        "https://www.indeed.com/jobs?q=secret+search",
        NOW,
    )
    .await
    .unwrap();
    assert_eq!(out.plan.method, Method::EmailAlert);
    let list = followed(&db).await.unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].domain, "indeed.com");
    // Following twice keeps one entry; the request is counted twice.
    add(&db, &Fake(HashMap::new()), "indeed.com", NOW)
        .await
        .unwrap();
    assert_eq!(followed(&db).await.unwrap().len(), 1);
    let raw = db.get_setting(USAGE_KEY).await.unwrap().unwrap();
    assert_eq!(raw, r#"{"indeed.com":{"email_alert":2}}"#);
    assert!(!raw.contains("secret"));
    stop_following(&db, "indeed.com").await.unwrap();
    assert!(followed(&db).await.unwrap().is_empty());
}

#[tokio::test]
async fn an_unsupported_site_is_counted_but_not_followed() {
    let db = Db::open_in_memory().await.unwrap();
    let out = add(
        &db,
        &Fake(HashMap::new()),
        "https://www.dice.com/jobs?q=rust",
        NOW,
    )
    .await
    .unwrap();
    assert_eq!(out.plan.method, Method::Unsupported);
    assert!(out.message.contains("dice.com"));
    assert!(followed(&db).await.unwrap().is_empty());
    assert_eq!(
        db.get_setting(USAGE_KEY).await.unwrap().unwrap(),
        r#"{"dice.com":{"unsupported":1}}"#
    );
}

#[tokio::test]
async fn text_that_is_not_a_site_is_never_counted() {
    let db = Db::open_in_memory().await.unwrap();
    let out = add(&db, &Fake(HashMap::new()), "remote rust jobs for me", NOW)
        .await
        .unwrap();
    assert_eq!(out.plan.method, Method::Unsupported);
    assert_eq!(db.get_setting(USAGE_KEY).await.unwrap(), None);
    assert!(add(&db, &Fake(HashMap::new()), "  ", NOW).await.is_err());
}

#[tokio::test]
async fn a_supported_board_is_watched_as_a_company() {
    let db = Db::open_in_memory().await.unwrap();
    let mut m = HashMap::new();
    m.insert(
        "https://boards-api.greenhouse.io/v1/boards/stripe/jobs?content=true".to_string(),
        r#"{"jobs":[{"title":"PM","absolute_url":"https://boards.greenhouse.io/stripe/jobs/1","location":{"name":"NYC"},"content":""}]}"#.to_string(),
    );
    let out = add(&db, &Fake(m), "https://boards.greenhouse.io/stripe", NOW)
        .await
        .unwrap();
    assert_eq!(out.plan.method, Method::Direct, "{}", out.message);
    assert!(out.company_id.is_some());
    assert_eq!(
        db.get_setting(USAGE_KEY).await.unwrap().unwrap(),
        r#"{"greenhouse.io":{"direct":1}}"#
    );
}

#[test]
fn systems_without_a_feed_are_followed_by_browser_capture() {
    let p = plan("https://careers-acme.icims.com/jobs/search");
    assert_eq!(p.method, Method::Extension);
    assert_eq!(p.name, "iCIMS");
    assert_eq!(p.domain.as_deref(), Some("icims.com"));
    assert_eq!(p.steps.len(), 3);
    assert_eq!(
        p.open_url.as_deref(),
        Some("https://careers-acme.icims.com/jobs/search")
    );
}

#[tokio::test]
async fn adding_an_icims_page_is_counted_by_system_and_followed() {
    let db = Db::open_in_memory().await.unwrap();
    let out = add(
        &db,
        &Fake(HashMap::new()),
        "https://careers-acme.icims.com/jobs/search?q=nurse",
        NOW,
    )
    .await
    .unwrap();
    assert_eq!(out.plan.method, Method::Extension);
    assert_eq!(followed(&db).await.unwrap()[0].domain, "icims.com");
    assert_eq!(
        db.get_setting(USAGE_KEY).await.unwrap().unwrap(),
        r#"{"icims.com":{"extension":1}}"#
    );
}
