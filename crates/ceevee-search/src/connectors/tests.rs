use super::*;
use crate::categories::Criteria;
use sources::FetchFuture;

const DICE: &str = r#"event: message
data: {"jsonrpc":"2.0","id":1,"result":{"content":[{"type":"text","text":"{\"data\":[{\"title\":\"Project Manager\",\"summary\":\"Lead delivery\",\"jobLocation\":{\"displayName\":\"Austin, Texas, USA\"},\"detailsPageUrl\":\"https://www.dice.com/job-detail/abc?utm_source=x\",\"salary\":\"$90k\",\"companyName\":\"Acme\",\"isRemote\":false},{\"title\":\"Welder\",\"detailsPageUrl\":\"https://www.dice.com/job-detail/def\",\"companyName\":\"Forge\"}]}"}]}}

"#;

const ZIP: &str = r#"{"result":{"content":[{"type":"text","text":"{\"structuredContent\":{\"results\":[{\"listing_key\":\"k1\",\"title\":\"Project Manager\",\"company\":\"Globex\",\"location\":\"Austin, Texas\",\"is_remote\":true,\"salary\":{\"min_annual\":80000,\"max_annual\":120000},\"job_redirect_url\":\"https://www.ziprecruiter.com/job-redirect?x=1\",\"job_type\":\"Full-time\"}]}}"}]}}"#;

struct Fake;
impl Fetcher for Fake {
    fn get(&self, url: String) -> FetchFuture {
        Box::pin(async move { Err(Error::Other(format!("{url}: no"))) })
    }
    fn post_mcp(&self, url: String, body: String) -> FetchFuture {
        let sent: Value = serde_json::from_str(&body).unwrap();
        assert_eq!(sent["method"], "tools/call");
        assert_eq!(sent["params"]["name"], "search_jobs");
        let r = if url == Site::Dice.endpoint() {
            Ok(DICE.to_string())
        } else {
            Ok(ZIP.to_string())
        };
        Box::pin(async move { r })
    }
}

fn pm() -> Criteria {
    Criteria {
        titles: vec!["project manager".into()],
        locations: vec!["Austin".into()],
        ..Criteria::default()
    }
}

#[test]
fn decode_reads_json_and_event_streams() {
    assert!(decode(DICE).unwrap().get("result").is_some());
    assert!(decode(ZIP).unwrap().get("result").is_some());
    assert!(decode("nonsense").is_err());
}

#[test]
fn dice_results_parse_without_tracking_parameters() {
    let inner = tool_json(&decode(DICE).unwrap()).unwrap();
    let v = parse_dice(&inner);
    assert_eq!(v.len(), 2);
    assert_eq!(v[0].url, "https://www.dice.com/job-detail/abc");
    assert_eq!(v[0].company, "Acme");
    assert_eq!(v[0].pay.as_deref(), Some("$90k"));
}

#[test]
fn zip_results_parse_pay_and_remote() {
    let inner = tool_json(&decode(ZIP).unwrap()).unwrap();
    let v = parse_zip(&inner);
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].location.as_deref(), Some("Remote, Austin, Texas"));
    assert_eq!(v[0].pay.as_deref(), Some("$80000 - $120000 a year"));
}

#[test]
fn errors_from_the_site_are_reported() {
    let e = json!({"error":{"message":"rate limited"}});
    assert!(tool_json(&e)
        .unwrap_err()
        .to_string()
        .contains("rate limited"));
    let e = json!({"result":{"isError":true,"content":[]}});
    assert!(tool_json(&e).is_err());
}

#[tokio::test]
async fn nothing_is_searched_without_a_job_type() {
    let db = Db::open_in_memory().await.unwrap();
    let s = run_all(&db, &Fake, "2026-12-19T00:00:00Z").await.unwrap();
    assert_eq!((s.new, s.boards_ok, s.failures.len()), (0, 0, 0));
}

#[tokio::test]
async fn only_jobs_that_fit_a_job_type_are_kept() {
    let db = Db::open_in_memory().await.unwrap();
    categories::create(&db, "PM", &pm()).await.unwrap();
    let s = run_all(&db, &Fake, "2026-12-19T00:00:00Z").await.unwrap();
    // Dice: Project Manager kept, Welder filtered. ZipRecruiter: a different company's job.
    assert_eq!(s.boards_ok, 2);
    assert_eq!(s.new, 2);
    assert_eq!(s.filtered, 1);
    assert!(s.failures.is_empty(), "{:?}", s.failures);
    let rows = crate::postings::recent(&db, 10).await.unwrap();
    assert_eq!(rows.len(), 2);
    // The same search again finds the same jobs, not new ones.
    let again = run_all(&db, &Fake, "2026-12-19T01:00:00Z").await.unwrap();
    assert_eq!(again.new, 0);
}

#[tokio::test]
async fn a_site_can_be_turned_off() {
    let db = Db::open_in_memory().await.unwrap();
    categories::create(&db, "PM", &pm()).await.unwrap();
    assert!(is_enabled(&db, Site::Dice).await.unwrap());
    set_enabled(&db, Site::Dice, false).await.unwrap();
    set_enabled(&db, Site::ZipRecruiter, false).await.unwrap();
    let s = run_all(&db, &Fake, "2026-12-19T00:00:00Z").await.unwrap();
    assert_eq!((s.new, s.boards_ok), (0, 0));
}

#[test]
fn queries_use_titles_and_places() {
    let cats = vec![Category {
        id: 1,
        name: "x".into(),
        criteria: Criteria {
            titles: vec!["designer".into(), "ux designer".into()],
            remote_only: true,
            ..Criteria::default()
        },
        priority: 0,
        active: true,
    }];
    let q = queries(&cats);
    assert_eq!(q.len(), 2);
    assert_eq!(q[0].location.as_deref(), Some("Remote"));
    let call = tool_call(Site::Dice, &q[0]);
    assert_eq!(call["params"]["arguments"]["workplace_types"][0], "Remote");
}
