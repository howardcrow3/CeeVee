use super::*;
use crate::categories::Criteria;
use sources::FetchFuture;
use std::collections::HashMap;

const REMOTEOK: &str = r#"[{"legal":"Please link back"},
 {"position":"Project Manager","company":"Acme","location":"US Only","salary_min":90000,"salary_max":120000,
  "description":"<p>Lead &amp; ship</p>","url":"https://remoteOK.com/remote-jobs/pm-acme-1","apply_url":"https://remoteOK.com/x"},
 {"position":"Welder","company":"Forge","location":"","salary_min":0,"salary_max":0,"url":"https://remoteOK.com/remote-jobs/welder-2"},
 {"company":"No title","url":"https://remoteOK.com/remote-jobs/x"}]"#;

const WWR: &str = r#"<?xml version="1.0"?><rss version="2.0"><channel><item>
<title>Globex: Project Manager, Platform</title><region>Anywhere in the World</region>
<description>&lt;p&gt;Run the &amp;amp; platform&lt;/p&gt;</description>
<guid>https://weworkremotely.com/remote-jobs/globex-pm-1</guid>
<link>https://weworkremotely.com/remote-jobs/globex-pm-1?utm_source=rss</link></item>
<item><title>Plain title</title><guid>https://weworkremotely.com/remote-jobs/plain-2</guid></item></channel></rss>"#;

const HIMALAYAS_1: &str = r#"{"nextCursor":"abc_1","jobs":[{"title":"Project Manager","companyName":"Initech",
 "locationRestrictions":["United States","Canada"],"minSalary":80000,"maxSalary":100000,"currency":"USD",
 "description":"<p>Plan work</p>","applicationLink":"https://himalayas.app/companies/initech/jobs/pm?utm_source=api"}]}"#;
const HIMALAYAS_2: &str = r#"{"nextCursor":null,"jobs":[{"title":"Welder","companyName":"Forge","locationRestrictions":[],
 "guid":"https://himalayas.app/companies/forge/jobs/welder"}]}"#;

const USAJOBS: &str = r#"{"source":"USAJOBS","retrieved":"2026-12-23T18:17:00Z","total":3,"jobs":[
 {"id":"A-1","title":"Project Manager","org":"Space Command","dept":"Department of the Navy","loc":"San Diego, California",
  "url":"https://www.usajobs.gov:443/job/111","apply":"https://www.usajobs.gov/job/111/apply","pay_min":90000.0,"pay_max":120000.0,
  "pay_per":"Per Year","posted":"2026-12-01","closes":"2026-12-31","cats":["Management"],"summary":"Lead projects."},
 {"id":"A-2","title":"Project Manager (closed)","org":"Old Agency","url":"https://www.usajobs.gov/job/222","closes":"2026-12-01"},
 {"id":"A-3","title":"Project Manager (odd link)","org":"X","url":"https://example.com/job/333","closes":"2027-01-01"},
 {"id":"A-4","title":"Welder","org":"","dept":"Department of Energy","url":"https://www.usajobs.gov/job/444"}]}"#;

struct Fake(HashMap<String, String>);
impl Fetcher for Fake {
    fn get(&self, url: String) -> FetchFuture {
        let r = self.0.get(&url).cloned();
        Box::pin(async move { r.ok_or_else(|| Error::Other(format!("{url}: no such feed"))) })
    }
}

fn fake() -> Fake {
    let mut m = HashMap::new();
    m.insert(Feed::RemoteOk.url().to_string(), REMOTEOK.to_string());
    m.insert(Feed::WeWorkRemotely.url().to_string(), WWR.to_string());
    m.insert(Feed::Himalayas.url().to_string(), HIMALAYAS_1.to_string());
    m.insert(
        format!("{}&cursor=abc_1", Feed::Himalayas.url()),
        HIMALAYAS_2.to_string(),
    );
    m.insert(Feed::UsaJobs.url().to_string(), USAJOBS.to_string());
    Fake(m)
}

#[test]
fn remoteok_skips_the_terms_entry_and_keeps_the_link_back() {
    let v = parse_remoteok(REMOTEOK).unwrap();
    assert_eq!(v.len(), 2);
    assert_eq!(v[0].url, "https://remoteOK.com/remote-jobs/pm-acme-1");
    assert_eq!(v[0].pay.as_deref(), Some("$90,000 - $120,000"));
    assert_eq!(v[0].body.as_deref(), Some("Lead & ship"));
    assert_eq!(v[1].location.as_deref(), Some("Remote"));
    assert_eq!(v[1].pay, None);
    assert!(parse_remoteok("not json").is_err());
}

#[test]
fn weworkremotely_splits_company_and_title() {
    let v = parse_weworkremotely(WWR).unwrap();
    assert_eq!(v.len(), 2);
    assert_eq!(v[0].company, "Globex");
    assert_eq!(v[0].title, "Project Manager, Platform");
    assert_eq!(
        v[0].url,
        "https://weworkremotely.com/remote-jobs/globex-pm-1"
    );
    assert_eq!(v[0].body.as_deref(), Some("Run the & platform"));
    assert_eq!(v[1].title, "Plain title");
    assert!(parse_weworkremotely("<html>").is_err());
}

#[test]
fn himalayas_reads_places_pay_and_cursor() {
    let (v, next) = parse_himalayas(HIMALAYAS_1).unwrap();
    assert_eq!(next.as_deref(), Some("abc_1"));
    assert_eq!(
        v[0].location.as_deref(),
        Some("Remote (United States, Canada)")
    );
    assert_eq!(v[0].pay.as_deref(), Some("$80,000 - $100,000"));
    assert!(v[0].url.starts_with("https://himalayas.app/"));
    let (v2, next2) = parse_himalayas(HIMALAYAS_2).unwrap();
    assert_eq!(next2, None);
    assert_eq!(v2[0].location.as_deref(), Some("Remote"));
}

#[test]
fn pay_in_other_currencies_names_the_currency() {
    assert_eq!(
        pay_range(Some(60000), Some(70000), Some("EUR")).as_deref(),
        Some("60,000 - 70,000 EUR")
    );
    assert_eq!(pay_range(Some(0), Some(0), None), None);
}

#[tokio::test]
async fn himalayas_is_read_across_pages() {
    let all = fetch_feed(&fake(), Feed::Himalayas, "2026-12-23")
        .await
        .unwrap();
    assert_eq!(all.len(), 2);
}

#[tokio::test]
async fn nothing_is_read_without_a_job_type() {
    let db = Db::open_in_memory().await.unwrap();
    let s = run_all(&db, &fake(), "2026-12-23T00:00:00Z").await.unwrap();
    assert_eq!((s.new, s.boards_ok, s.failures.len()), (0, 0, 0));
}

#[tokio::test]
async fn only_jobs_that_fit_a_job_type_are_kept_and_each_credits_its_site() {
    let db = Db::open_in_memory().await.unwrap();
    categories::create(
        &db,
        "PM",
        &Criteria {
            titles: vec!["project manager".into()],
            ..Criteria::default()
        },
    )
    .await
    .unwrap();
    let s = run_all(&db, &fake(), "2026-12-23T00:00:00Z").await.unwrap();
    assert_eq!(s.boards_ok, 4);
    assert_eq!(s.new, 4);
    assert_eq!(s.filtered, 4);
    assert!(s.failures.is_empty(), "{:?}", s.failures);
    let rows = crate::postings::recent(&db, 10).await.unwrap();
    let mut sources: Vec<_> = rows.iter().map(|r| r.source.as_str()).collect();
    sources.sort();
    assert_eq!(
        sources,
        ["himalayas", "remoteok", "usajobs", "weworkremotely"]
    );
    let again = run_all(&db, &fake(), "2026-12-23T01:00:00Z").await.unwrap();
    assert_eq!(again.new, 0);
}

#[tokio::test]
async fn a_feed_can_be_turned_off_and_a_bad_one_does_not_stop_the_rest() {
    let db = Db::open_in_memory().await.unwrap();
    categories::create(&db, "Any", &Criteria::default())
        .await
        .unwrap();
    assert!(is_enabled(&db, Feed::RemoteOk).await.unwrap());
    set_enabled(&db, Feed::RemoteOk, false).await.unwrap();
    let mut f = fake();
    f.0.remove(Feed::WeWorkRemotely.url());
    let s = run_all(&db, &f, "2026-12-23T00:00:00Z").await.unwrap();
    assert_eq!(s.boards_ok, 2);
    assert_eq!(s.failures.len(), 1);
    assert!(s.failures[0].starts_with("We Work Remotely"));
}

#[test]
fn feeds_round_trip_by_name() {
    for f in FEEDS {
        assert_eq!(Feed::parse(f.source()), Some(f));
        assert!(f.credit().ends_with("job board") || f == Feed::UsaJobs);
    }
    assert_eq!(Feed::parse("dice"), None);
}

#[test]
fn usajobs_keeps_official_links_credit_and_open_jobs_only() {
    let v = parse_usajobs(USAJOBS, "2026-12-23").unwrap();
    // The closed job and the one with a link that is not usajobs.gov are dropped.
    let titles: Vec<_> = v.iter().map(|p| p.title.as_str()).collect();
    assert_eq!(titles, ["Project Manager", "Welder"]);
    assert_eq!(v[0].url, "https://www.usajobs.gov/job/111");
    assert_eq!(v[0].company, "Space Command");
    assert_eq!(v[0].location.as_deref(), Some("San Diego, California"));
    assert_eq!(v[0].pay.as_deref(), Some("$90,000 - $120,000 per year"));
    let body = v[0].body.as_deref().unwrap();
    assert!(body.contains("Department of the Navy."));
    assert!(body.contains("Lead projects."));
    assert!(body.contains("Closes 2026-12-31."));
    assert!(body.contains("Source: USAJOBS, retrieved 2026-12-23."));
    // No organisation: the department stands in, and nothing invents a closing date.
    assert_eq!(v[1].company, "Department of Energy");
    assert!(!v[1].body.as_deref().unwrap().contains("Closes"));
    assert!(parse_usajobs("{}", "2026-12-23").is_err());
}
