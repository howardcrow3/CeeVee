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
    // Known jobs are named too, so the app can show them when asked.
    assert_eq!((a.ids.len(), &a.ids), (1, &b.ids));
}

#[test]
fn careers_pages_on_systems_without_a_feed_give_plain_job_links() {
    let ok = |href: &str| no_feed_job_url(href).map(|(s, u)| (s.name(), u));
    assert_eq!(
        ok("https://careers-acme.icims.com/jobs/1234/staff-nurse/job?mobile=false&utm_source=x"),
        Some((
            "iCIMS",
            "https://careers-acme.icims.com/jobs/1234/staff-nurse/job".into()
        ))
    );
    assert_eq!(
        ok("https://jobs.jobvite.com/acme/job/oAbC123?nl=1").map(|x| x.0),
        Some("Jobvite")
    );
    assert_eq!(
        ok("https://acme.taleo.net/careersection/ex/jobdetail.ftl?job=2100123&lang=en&src=x"),
        Some((
            "Taleo",
            "https://acme.taleo.net/careersection/ex/jobdetail.ftl?job=2100123".into()
        ))
    );
    assert_eq!(
        ok("https://career5.successfactors.com/career?career_company=acme&career_job_req_id=1234&utm=x").map(|x| x.0),
        Some("SuccessFactors")
    );
    assert_eq!(
        ok("https://recruiting.ultipro.com/ACM1000/JobBoard/abc/OpportunityDetail?opportunityId=1b2c").map(|x| x.0),
        Some("UKG")
    );
    assert_eq!(
        ok("https://acme.applytojob.com/apply/AbC123/Nurse?source=x").map(|x| x.0),
        Some("JazzHR")
    );
    assert_eq!(
        ok("https://recruiting.paylocity.com/Recruiting/Jobs/Details/987654").map(|x| x.0),
        Some("Paylocity")
    );
    assert_eq!(
        ok("https://workforcenow.adp.com/mascsr/default/mdf/recruitment/recruitment.html?cid=abc&ccId=1&jobId=5&lang=en_US&source=x").map(|x| x.0),
        Some("ADP")
    );
    assert_eq!(
        ok("https://acme.fa.us2.oraclecloud.com/hcmUI/CandidateExperience/en/sites/CX/job/4521")
            .map(|x| x.0),
        Some("Oracle Recruiting")
    );
}

#[test]
fn look_alike_hosts_and_non_job_pages_are_refused() {
    for bad in [
        "https://icims.com.evil.example/jobs/1234/x/job",
        "https://evil.example/jobs/1234/x/job?host=icims.com",
        "https://careers-acme.icims.com/jobs/search?ss=1",
        "https://acme.taleo.net/careersection/ex/jobsearch.ftl",
        "javascript:alert(1)",
        "https://acme.applytojob.com/",
    ] {
        assert_eq!(no_feed_job_url(bad), None, "{bad}");
    }
    assert!(no_feed_system("https://careers-acme.icims.com/jobs/search").is_some());
    assert!(no_feed_system("https://example.com/careers").is_none());
}

#[test]
fn browser_listings_from_these_systems_are_stored_with_their_system() {
    let out = from_browser(&[job(
        "Staff Nurse",
        "Acme",
        "https://careers-acme.icims.com/jobs/1234/staff-nurse/job?x=1",
    )]);
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].source, "browser:icims");
    assert_eq!(
        out[0].url,
        "https://careers-acme.icims.com/jobs/1234/staff-nurse/job"
    );
}

#[test]
fn newer_addresses_of_the_no_feed_systems_are_known() {
    for (url, sys) in [
        (
            "https://acme.rec.pro.ukg.net/A/JobBoard/1/OpportunityDetail?opportunityId=11-22",
            NoFeed::Ukg,
        ),
        (
            "https://recruiting.ultipro.ca/A/JobBoard/1/OpportunityDetail?opportunityId=11-22",
            NoFeed::Ukg,
        ),
        (
            "https://career5.sapsf.eu/career?career_job_req_id=9",
            NoFeed::SuccessFactors,
        ),
    ] {
        assert_eq!(no_feed_job_url(url).map(|j| j.0), Some(sys), "{url}");
    }
}
