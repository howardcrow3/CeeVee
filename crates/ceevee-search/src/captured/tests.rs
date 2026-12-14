use super::*;

fn job(title: &str, company: &str, url: &str) -> BrowserJob {
    BrowserJob {
        title: title.into(),
        company: company.into(),
        location: Some(" Austin,  TX ".into()),
        url: url.into(),
    }
}

#[test]
fn only_real_job_links_on_the_site_count() {
    let li = |u| job_url(Site::LinkedIn, u);
    assert_eq!(
        li("https://www.linkedin.com/jobs/view/3912345678/?refId=x").as_deref(),
        Some("https://www.linkedin.com/jobs/view/3912345678")
    );
    assert_eq!(
        li("https://evil.example/jobs/view/3912345678?x=linkedin.com"),
        None
    );
    assert_eq!(
        li("https://linkedin.com.evil.example/jobs/view/3912345678"),
        None
    );
    assert_eq!(
        li("javascript:alert(1)//linkedin.com/jobs/view/3912345678"),
        None
    );
    assert_eq!(
        job_url(
            Site::Indeed,
            "https://www.indeed.com/viewjob?jk=a1b2c3d4e5f60718&from=serp"
        )
        .as_deref(),
        Some("https://www.indeed.com/viewjob?jk=a1b2c3d4e5f60718")
    );
    assert_eq!(
        job_url(
            Site::Indeed,
            "https://evil.example/viewjob?jk=a1b2c3d4e5f60718&u=indeed.com"
        ),
        None
    );
}

#[test]
fn browser_listings_are_cleaned_and_limited() {
    let jobs = vec![
        job(
            "  Staff   Nurse ",
            "Mercy Hospital",
            "https://www.indeed.com/viewjob?jk=a1b2c3d4e5f60718",
        ),
        job(
            "Staff Nurse",
            "Mercy Hospital",
            "https://www.indeed.com/viewjob?jk=a1b2c3d4e5f60718&x=1",
        ),
        job(
            "Fake",
            "Evil",
            "https://evil.example/viewjob?jk=a1b2c3d4e5f60718",
        ),
        job("", "Acme", "https://www.linkedin.com/jobs/view/3912345678"),
        job(
            "Analyst",
            "Acme",
            "https://www.linkedin.com/jobs/view/3912345678",
        ),
    ];
    let out = from_browser(&jobs);
    assert_eq!(out.len(), 2);
    assert_eq!(out[0].title, "Staff Nurse");
    assert_eq!(out[0].location.as_deref(), Some("Austin, TX"));
    assert_eq!(out[0].source, "browser:indeed");
    assert_eq!(out[1].source, "browser:linkedin");
    let many: Vec<_> = (0..300)
        .map(|i| {
            job(
                "T",
                "C",
                &format!("https://www.linkedin.com/jobs/view/{}", 1_000_000 + i),
            )
        })
        .collect();
    assert_eq!(from_browser(&many).len(), MAX_BROWSER_JOBS);
}

#[tokio::test]
async fn stored_jobs_are_scored_and_not_repeated() {
    let db = Db::open_in_memory().await.unwrap();
    let p = from_browser(&[job(
        "Analyst",
        "Acme",
        "https://www.linkedin.com/jobs/view/3912345678",
    )]);
    let a = store(&db, &p, "2026-12-14T10:00:00Z").await.unwrap();
    assert_eq!((a.new, a.duplicates), (1, 0));
    let b = store(&db, &p, "2026-12-14T11:00:00Z").await.unwrap();
    assert_eq!((b.new, b.duplicates), (0, 1));
}
