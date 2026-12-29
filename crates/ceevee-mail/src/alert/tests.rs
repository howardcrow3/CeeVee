use super::*;

fn mail(from: &str, html: Option<&str>, body: &str) -> ParsedMail {
    ParsedMail {
        message_id: None,
        references: vec![],
        from_name: None,
        from_address: Some(from.into()),
        reply_to: None,
        subject: "Job alert".into(),
        sent_at: None,
        body: body.into(),
        html: html.map(String::from),
        bulk: false,
    }
}

const LINKEDIN_HTML: &str = r#"<html><body>
<p>Your job alert for product manager in Boston</p>
<table><tr><td><a href="https://www.linkedin.com/comm/jobs/view/3912345678?trackingId=abc&amp;refId=x">Senior Product Manager</a></td></tr>
<tr><td>Acme Health</td></tr><tr><td>Boston, MA</td></tr></table>
<table><tr><td><a href="https://www.linkedin.com/comm/jobs/view/3999999999?trk=1">Product Manager, Growth</a></td></tr>
<tr><td>Brightpath &middot; Remote</td></tr></table>
<a href="https://www.linkedin.com/comm/jobs/search?keywords=pm">See all jobs</a>
<a href="https://www.linkedin.com/e/unsubscribe?x=1">Unsubscribe</a>
</body></html>"#;

#[test]
fn site_comes_from_the_sender() {
    assert_eq!(
        site_of(&mail("jobalerts-noreply@linkedin.com", None, "")),
        Some(Site::LinkedIn)
    );
    assert_eq!(
        site_of(&mail("alert@indeed.com", None, "")),
        Some(Site::Indeed)
    );
    assert_eq!(
        site_of(&mail("noreply@jobs.indeed.com", None, "")),
        Some(Site::Indeed)
    );
    assert_eq!(site_of(&mail("x@notlinkedin.com", None, "")), None);
}

#[test]
fn reads_linkedin_alert_html() {
    let jobs = parse_alert(
        Site::LinkedIn,
        &mail("jobalerts-noreply@linkedin.com", Some(LINKEDIN_HTML), ""),
    );
    assert_eq!(jobs.len(), 2, "{jobs:?}");
    assert_eq!(jobs[0].title, "Senior Product Manager");
    assert_eq!(jobs[0].company, "Acme Health");
    assert_eq!(jobs[0].location.as_deref(), Some("Boston, MA"));
    assert_eq!(jobs[0].url, "https://www.linkedin.com/jobs/view/3912345678");
    assert_eq!(jobs[0].source, "email:linkedin");
    assert_eq!(jobs[1].company, "Brightpath");
    assert_eq!(jobs[1].location.as_deref(), Some("Remote"));
}

#[test]
fn reads_indeed_alert_html() {
    let html = r#"<div><a href="https://www.indeed.com/rc/clk?jk=a1b2c3d4e5f60718&amp;fromjk=a1&amp;from=alert">Registered Nurse</a>
<div>Mercy Hospital - Austin, TX</div></div>
<div><a href="https://cts.indeed.com/v3/H4sI">Click here</a></div>
<a href="https://www.indeed.com/settings/alerts">Manage alerts</a>"#;
    let jobs = parse_alert(Site::Indeed, &mail("alert@indeed.com", Some(html), ""));
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    assert_eq!(jobs[0].title, "Registered Nurse");
    assert_eq!(jobs[0].company, "Mercy Hospital");
    assert_eq!(jobs[0].location.as_deref(), Some("Austin, TX"));
    assert_eq!(
        jobs[0].url,
        "https://www.indeed.com/viewjob?jk=a1b2c3d4e5f60718"
    );
}

#[test]
fn plain_text_alert_uses_the_three_lines_above_each_link() {
    let body = "New jobs for you\n\nData Analyst\nNorthwind\nChicago, IL\nView job: https://www.linkedin.com/comm/jobs/view/4001112223?x=1\n\nSee all jobs: https://www.linkedin.com/comm/jobs/search?k=1\n";
    let jobs = parse_alert(
        Site::LinkedIn,
        &mail("jobalerts-noreply@linkedin.com", None, body),
    );
    assert_eq!(jobs.len(), 1, "{jobs:?}");
    assert_eq!(jobs[0].title, "Data Analyst");
    assert_eq!(jobs[0].company, "Northwind");
    assert_eq!(jobs[0].location.as_deref(), Some("Chicago, IL"));
}

#[test]
fn a_job_without_a_company_or_a_site_link_is_left_out() {
    let html = r#"<a href="https://evil.example/jobs/view/3912345678">Fake Job</a><div>Co</div>
<a href="https://www.linkedin.com/comm/jobs/view/3912345678">Title Only</a>"#;
    let jobs = parse_alert(
        Site::LinkedIn,
        &mail("jobalerts-noreply@linkedin.com", Some(html), ""),
    );
    assert!(jobs.is_empty(), "{jobs:?}");
}

#[test]
fn the_same_job_is_listed_once() {
    let html = r#"<a href="https://www.linkedin.com/comm/jobs/view/3912345678">Engineer</a><div>Acme</div><div>NYC</div>
<a href="https://www.linkedin.com/comm/jobs/view/3912345678?again=1">Engineer</a><div>Acme</div><div>NYC</div>"#;
    let jobs = parse_alert(
        Site::LinkedIn,
        &mail("jobalerts-noreply@linkedin.com", Some(html), ""),
    );
    assert_eq!(jobs.len(), 1);
}
