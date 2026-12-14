use super::*;
use std::collections::HashMap;

/// Pages by address; a page may be listed as ending at another address (a redirect).
struct Site(HashMap<String, (String, String)>);
impl Site {
    fn new() -> Self {
        Self(HashMap::new())
    }
    fn page(mut self, url: &str, body: &str) -> Self {
        self.0.insert(url.into(), (url.into(), body.into()));
        self
    }
    fn redirect(mut self, url: &str, to: &str, body: &str) -> Self {
        self.0.insert(url.into(), (to.into(), body.into()));
        self
    }
}
impl Fetcher for Site {
    fn get(&self, url: String) -> sources::FetchFuture {
        let r = self.0.get(&url).map(|p| p.1.clone());
        Box::pin(async move { r.ok_or_else(|| ceevee_core::Error::Other("404".into())) })
    }
    fn get_page(&self, url: String) -> sources::PageFuture {
        let r = self.0.get(&url).cloned();
        Box::pin(async move { r.ok_or_else(|| ceevee_core::Error::Other("404".into())) })
    }
    fn post_json(&self, url: String, _b: String) -> sources::FetchFuture {
        self.get(url)
    }
}

const WORKDAY_JOBS: &str = "https://acme.wd5.myworkdayjobs.com/wday/cxs/acme/External/jobs";
const WORKDAY_LIST: &str =
    r#"{"total":1,"jobPostings":[{"title":"Analyst","externalPath":"/job/x_1"}]}"#;

#[test]
fn finds_board_links_in_html_and_escaped_json() {
    let html = r#"<a href="https://boards.greenhouse.io/acme/jobs/1">x</a>
        {"u":"https:\/\/jobs.lever.co\/acme-co"} <iframe src='https://acme.wd1.myworkdayjobs.com/en-US/Careers'></iframe>
        <a href="https://example.com/jobs">other</a>"#;
    let got = board_links(html);
    assert_eq!(
        got,
        vec![
            (BoardKind::Greenhouse, "acme".to_string()),
            (BoardKind::Lever, "acme-co".to_string()),
            (BoardKind::Workday, "acme:1:Careers".to_string()),
        ]
    );
}

#[test]
fn ranks_careers_links_and_makes_them_absolute() {
    let html = r#"<a href="/about">About</a><a href="/careers/">Join</a>
        <a href="/x">We're hiring!</a><a href="mailto:jobs@acme.com">Careers</a>"#;
    let got = careers_links(html, "https://www.acme.com/");
    assert_eq!(got[0], "https://www.acme.com/careers/");
    assert!(got.contains(&"https://www.acme.com/x".to_string()));
    assert!(!got.iter().any(|u| u.starts_with("mailto")));
}

#[tokio::test]
async fn follows_the_careers_page_to_a_workday_board() {
    let f = Site::new()
        .page(
            "https://acme.com",
            r#"<a href="/company/careers">Careers</a>"#,
        )
        .page(
            "https://acme.com/company/careers",
            r#"<a href="https://acme.wd5.myworkdayjobs.com/en-US/External">Search jobs</a>"#,
        )
        .page(WORKDAY_JOBS, WORKDAY_LIST);
    let b = find_board(&f, "https://acme.com", "Acme", None)
        .await
        .unwrap();
    assert_eq!(
        (b.kind, b.token.as_str()),
        (BoardKind::Workday, "acme:5:External")
    );
}

#[tokio::test]
async fn a_careers_link_that_redirects_to_the_board_is_followed() {
    let f = Site::new()
        .page("https://acme.com", "<p>hi</p>")
        .redirect(
            "https://acme.com/careers",
            "https://boards.greenhouse.io/acme",
            "<html></html>",
        )
        .page(
            "https://boards-api.greenhouse.io/v1/boards/acme/jobs?content=true",
            r#"{"jobs":[]}"#,
        );
    let b = find_board(&f, "https://acme.com", "Acme", None)
        .await
        .unwrap();
    assert_eq!((b.kind, b.token.as_str()), (BoardKind::Greenhouse, "acme"));
}

#[tokio::test]
async fn a_board_that_does_not_answer_is_not_accepted() {
    let f = Site::new().page(
        "https://acme.com",
        r#"<a href="https://boards.greenhouse.io/nobody">Careers</a>"#,
    );
    assert!(find_board(&f, "https://acme.com", "Acme", None)
        .await
        .is_none());
}

#[tokio::test]
async fn a_guessed_site_must_mention_the_company() {
    let f = Site::new().page(
        "https://acme.com",
        r#"<title>Totally Other Co</title><a href="https://jobs.lever.co/other">Careers</a>"#,
    );
    assert!(find_board(&f, "https://acme.com", "Acme", Some("acme"))
        .await
        .is_none());
}

#[tokio::test]
async fn careers_pages_that_link_to_the_other_systems_are_followed() {
    let f = Site::new()
        .page("https://acme.com", r#"<a href="/careers">Careers</a>"#)
        .page(
            "https://acme.com/careers",
            r#"<a href="https://acme.bamboohr.com/careers">Open roles</a>"#,
        )
        .page(
            "https://acme.bamboohr.com/careers/list",
            r#"{"result":[{"id":"1","jobOpeningName":"Driver"}]}"#,
        );
    let b = find_board(&f, "https://acme.com", "Acme", None)
        .await
        .unwrap();
    assert_eq!((b.kind, b.token.as_str()), (BoardKind::Bamboohr, "acme"));

    let f = Site::new()
        .redirect(
            "https://acme.com",
            "https://apply.workable.com/acme/",
            "<html></html>",
        )
        .page(
            "https://apply.workable.com/api/v1/widget/accounts/acme?details=true",
            r#"{"jobs":[]}"#,
        );
    let b = find_board(&f, "https://acme.com", "Acme", None)
        .await
        .unwrap();
    assert_eq!(b.kind, BoardKind::Workable);
}

#[test]
fn spots_every_board_system_on_a_careers_page() {
    let html = r#"
        <a href="https://jobs.smartrecruiters.com/Acme">a</a>
        <a href="https://apply.workable.com/acme/">b</a>
        <a href="https://acme.recruitee.com/">c</a>
        <a href="https://acme.breezy.hr/">d</a>
        <a href="https://acme.pinpointhq.com/">e</a>
        <a href="https://ats.rippling.com/acme/jobs">f</a>
        <a href="https://acme.teamtailor.com/jobs">g</a>
        <a href="https://acme.jobs.personio.de/">h</a>
        <a href="https://www.bamboohr.com/">not a company board</a>"#;
    let kinds: Vec<&str> = board_links(html).iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        kinds,
        [
            "smartrecruiters",
            "workable",
            "recruitee",
            "breezy",
            "pinpoint",
            "rippling",
            "teamtailor",
            "personio"
        ]
    );
}
