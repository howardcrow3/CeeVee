use super::*;

const PAGE: &str = r#"<html><head><title>Jobs - Acme</title>
<script type="application/ld+json">{"@context":"https://schema.org","@type":"JobPosting","title":"Senior Product Manager",
"description":"&lt;p&gt;Lead the roadmap &amp;amp; ship.&lt;/p&gt;&lt;ul&gt;&lt;li&gt;5+ years&lt;/li&gt;&lt;/ul&gt;",
"hiringOrganization":{"@type":"Organization","name":"Acme Corp"},
"jobLocation":{"@type":"Place","address":{"addressLocality":"Denver","addressRegion":"CO","addressCountry":"US"}},
"baseSalary":{"currency":"USD","value":{"minValue":150000,"maxValue":180000,"unitText":"YEAR"}}}</script>
<script>var x = "<p>not text</p>";</script></head><body><h1>Senior Product Manager</h1><p>Come work with us</p></body></html>"#;

#[test]
fn reads_structured_job_data() {
    let f = parse_html(PAGE);
    assert_eq!(f.title.as_deref(), Some("Senior Product Manager"));
    assert_eq!(f.company.as_deref(), Some("Acme Corp"));
    assert_eq!(f.location.as_deref(), Some("Denver, CO, US"));
    assert_eq!(f.pay.as_deref(), Some("150000-180000 USD per year"));
    assert!(f.body.contains("Lead the roadmap & ship."));
    assert!(f.body.contains("5+ years"));
    assert!(f.structured);
}

#[test]
fn finds_the_job_inside_a_graph() {
    let html = r#"<script type="application/ld+json">{"@graph":[{"@type":"WebSite"},{"@type":["JobPosting"],"title":"Nurse","hiringOrganization":"Mercy","jobLocationType":"TELECOMMUTE"}]}</script>"#;
    let f = parse_html(html);
    assert_eq!(f.title.as_deref(), Some("Nurse"));
    assert_eq!(f.company.as_deref(), Some("Mercy"));
    assert_eq!(f.location.as_deref(), Some("Remote"));
}

#[test]
fn falls_back_to_page_text_and_meta() {
    let html = r#"<head><title>PM &amp; Strategy</title><meta property="og:site_name" content="Globex"></head><body><script>x()</script><p>Hello</p><p>World</p></body>"#;
    let f = parse_html(html);
    assert_eq!(f.title.as_deref(), Some("PM & Strategy"));
    assert_eq!(f.company.as_deref(), Some("Globex"));
    assert!(!f.structured || f.complete());
    assert_eq!(f.body, "PM & Strategy\nHello\nWorld");
}

#[test]
fn greenhouse_api_answer() {
    let json = r#"{"title":"Data Engineer","company_name":"Initech","location":{"name":"Remote - US"},"content":"&lt;p&gt;Build &amp;amp; run pipelines&lt;/p&gt;"}"#;
    let f = parse_api(Api::Greenhouse, json, "initech");
    assert_eq!(f.title.as_deref(), Some("Data Engineer"));
    assert_eq!(f.company.as_deref(), Some("Initech"));
    assert_eq!(f.location.as_deref(), Some("Remote - US"));
    assert!(f.body.contains("Build & run pipelines"));
}

#[test]
fn lever_api_answer_names_company_from_the_board() {
    let json = r#"{"text":"Designer","categories":{"location":"Austin"},"descriptionPlain":"Design things"}"#;
    let f = parse_api(Api::Lever, json, "hooli-inc");
    assert_eq!(f.company.as_deref(), Some("Hooli Inc"));
    assert_eq!(f.title.as_deref(), Some("Designer"));
}

#[test]
fn picks_api_addresses() {
    let u = Url::parse("https://boards.greenhouse.io/acme/jobs/4012?gh_src=x").unwrap();
    assert_eq!(
        api_url(&u).unwrap().1,
        "https://boards-api.greenhouse.io/v1/boards/acme/jobs/4012"
    );
    let u = Url::parse("https://jobs.lever.co/acme/abc-123/apply").unwrap();
    assert_eq!(
        api_url(&u).unwrap().1,
        "https://api.lever.co/v0/postings/acme/abc-123"
    );
    assert!(api_url(&Url::parse("https://example.com/jobs/1").unwrap()).is_none());
}

#[test]
fn only_public_web_links_are_accepted() {
    assert!(validate_url("https://jobs.example.com/x#top").is_ok());
    assert_eq!(
        validate_url("https://jobs.example.com/x#top")
            .unwrap()
            .fragment(),
        None
    );
    for bad in [
        "ftp://example.com/x",
        "file:///etc/passwd",
        "http://localhost:8080/",
        "http://192.168.1.5/",
        "http://127.0.0.1/",
        "http://intranet/x",
        "nonsense",
        "javascript:alert(1)",
    ] {
        assert!(validate_url(bad).is_err(), "{bad}");
    }
}

#[test]
fn finds_the_link_in_a_message() {
    assert_eq!(
        first_link("add this https://x.com/job/1?a=b, please").as_deref(),
        Some("https://x.com/job/1?a=b")
    );
    assert_eq!(first_link("no link here"), None);
}

#[test]
fn decodes_entities() {
    assert_eq!(
        decode("a &amp; b &#39;c&#x27; &nbsp;d &bogus; &"),
        "a & b 'c'  d &bogus; &"
    );
}

async fn db() -> ceevee_db::Db {
    ceevee_db::Db::open_in_memory().await.unwrap()
}

fn facts() -> Facts {
    Facts {
        title: Some("Product Manager".into()),
        company: Some("Acme".into()),
        location: Some("Denver".into()),
        pay: None,
        body: "Lead things".into(),
        structured: true,
    }
}

#[tokio::test]
async fn adding_a_link_saves_the_job() {
    let db = db().await;
    let a = add(
        &db,
        "https://acme.com/jobs/1",
        &facts(),
        "2026-12-06T00:00:00Z",
    )
    .await
    .unwrap();
    assert!(!a.duplicate);
    let p = crate::postings::get(&db, a.id).await.unwrap();
    assert_eq!(p.source, "manual");
    assert_eq!(p.title, "Product Manager");
    assert_eq!(p.body.as_deref(), Some("Lead things"));
    let again = add(
        &db,
        "https://acme.com/jobs/1",
        &facts(),
        "2026-12-07T00:00:00Z",
    )
    .await
    .unwrap();
    assert_eq!(
        again,
        Added {
            id: a.id,
            duplicate: true
        }
    );
}

#[tokio::test]
async fn adding_needs_a_title_and_company() {
    let db = db().await;
    let mut f = facts();
    f.company = Some("  ".into());
    let e = add(&db, "https://acme.com/jobs/2", &f, "2026-12-06T00:00:00Z")
        .await
        .unwrap_err();
    assert!(e.to_string().contains("company"), "{e}");
}

#[test]
fn weak_titles_are_spotted() {
    assert!(weak_title("Role not stated in email", "OpenAI"));
    assert!(weak_title("Toptal Network", "Toptal"));
    assert!(weak_title("", "Acme"));
    assert!(!weak_title("SVP, Product", "Axios"));
    assert!(!weak_title("Acme Senior Product Manager, Payments", "Acme"));
}

#[test]
fn finds_job_links_but_not_unsubscribe_ones() {
    let text = "Hi,\nApply here: https://boards.greenhouse.io/openai/jobs/1234.\nhttps://mail.example.com/unsubscribe?x=1 (https://jobs.lever.co/acme/abc) http://localhost/x";
    let links: Vec<String> = job_links(text).iter().map(|u| u.to_string()).collect();
    assert_eq!(
        links,
        vec![
            "https://boards.greenhouse.io/openai/jobs/1234",
            "https://jobs.lever.co/acme/abc"
        ]
    );
}

#[test]
fn better_title_ignores_login_pages_and_company_only_titles() {
    let f = |t: &str, structured| Facts {
        title: Some(t.into()),
        structured,
        ..Facts::default()
    };
    assert_eq!(
        better_title(&f("Senior Product Manager", true), "Acme").as_deref(),
        Some("Senior Product Manager")
    );
    assert_eq!(better_title(&f("Sign in to continue", false), "Acme"), None);
    assert_eq!(better_title(&f("Acme Careers", false), "Acme"), None);
    assert_eq!(better_title(&f("", true), "Acme"), None);
    assert_eq!(better_title(&f("Interview Guide", false), "Acme"), None);
    assert_eq!(better_title(&f("Our story", false), "Acme"), None);
    assert!(better_title(&f("Privacy Counsel - Acme Careers", false), "Acme").is_some());
    assert_eq!(
        better_title(&f("VP of Product", false), "Acme").as_deref(),
        Some("VP of Product")
    );
}

#[tokio::test]
async fn an_unreachable_link_marks_the_job_checked_and_keeps_the_title() {
    use crate::postings::{ingest, Ingest, NewPosting};
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let Ingest::New(id) = ingest(
        &db,
        &NewPosting {
            source: "email".into(),
            url: "email:openai:rolenotstated".into(),
            company: "OpenAI".into(),
            title: "Role not stated in email".into(),
            location: None,
            level: None,
            pay: None,
            body: Some("See https://localhost/job/1".into()),
        },
        "2026-12-01T00:00:00Z",
    )
    .await
    .unwrap() else {
        panic!()
    };
    assert!(!repair_title(&db, id).await.unwrap());
    assert_eq!(
        crate::postings::get(&db, id).await.unwrap().title,
        "Role not stated in email"
    );
    assert_eq!(repair_email_titles(&db, 10).await.unwrap(), 0);
    let left: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM posting WHERE title_checked = 0")
        .fetch_one(db.pool())
        .await
        .unwrap();
    assert_eq!(left, 0);
}

#[test]
fn european_boards_have_an_api_too() {
    for (page, api) in [
        (
            "https://job-boards.eu.greenhouse.io/acme/jobs/1",
            "https://boards-api.greenhouse.io/v1/boards/acme/jobs/1",
        ),
        (
            "https://jobs.eu.lever.co/acme/abc/apply",
            "https://api.eu.lever.co/v0/postings/acme/abc",
        ),
    ] {
        assert_eq!(api_url(&Url::parse(page).unwrap()).unwrap().1, api);
    }
}

#[tokio::test]
async fn an_information_page_title_is_put_back_but_a_role_is_kept() {
    use crate::postings::{get, ingest, Ingest, NewPosting};
    let db = db().await;
    let mut ids = vec![];
    for (company, title) in [
        ("OpenAI", "Interview Guide"),
        ("Acme", "Interview Process Manager"),
    ] {
        let Ingest::New(id) = ingest(
            &db,
            &NewPosting {
                source: "email".into(),
                url: format!("email:{}:rolenotstatedinemail", company.to_lowercase()),
                company: company.into(),
                title: title.into(),
                location: None,
                level: None,
                pay: None,
                body: None,
            },
            "2026-12-01T00:00:00Z",
        )
        .await
        .unwrap() else {
            panic!()
        };
        ids.push(id);
    }
    repair_email_titles(&db, 10).await.unwrap();
    assert_eq!(
        get(&db, ids[0]).await.unwrap().title,
        "Role not stated in email"
    );
    assert_eq!(
        get(&db, ids[1]).await.unwrap().title,
        "Interview Process Manager"
    );
}
