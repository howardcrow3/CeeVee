use super::*;
use std::collections::HashMap;

const GH: &str = r#"{"jobs":[
 {"title":"Platform Engineer","absolute_url":"https://boards.greenhouse.io/acme/jobs/1",
  "location":{"name":"Remote, US"},"content":"&lt;p&gt;Build &amp; run the platform&lt;/p&gt;"},
 {"title":"","absolute_url":"https://boards.greenhouse.io/acme/jobs/2"}]}"#;
const LV: &str = r#"[{"text":"Staff Engineer","hostedUrl":"https://jobs.lever.co/globex/9",
 "categories":{"location":"Austin, TX"},"descriptionPlain":"Own the backend."}]"#;

fn gh() -> Board {
    Board {
        kind: BoardKind::Greenhouse,
        token: "acme".into(),
        company: "Acme".into(),
    }
}
fn lv() -> Board {
    Board {
        kind: BoardKind::Lever,
        token: "globex".into(),
        company: "Globex".into(),
    }
}

struct Fake(HashMap<String, std::result::Result<String, String>>);
impl Fetcher for Fake {
    fn get(&self, url: String) -> FetchFuture {
        let r = self
            .0
            .get(&url)
            .cloned()
            .unwrap_or(Err("no such board".into()));
        Box::pin(async move { r.map_err(Error::Other) })
    }
}

#[test]
fn greenhouse_feed_parses_and_skips_untitled() {
    let v = parse_feed(&gh(), GH).unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].location.as_deref(), Some("Remote, US"));
    assert_eq!(v[0].body.as_deref(), Some("Build & run the platform"));
    assert_eq!(v[0].source, "greenhouse");
}

#[test]
fn lever_feed_parses() {
    let v = parse_feed(&lv(), LV).unwrap();
    assert_eq!(v[0].title, "Staff Engineer");
    assert_eq!(v[0].location.as_deref(), Some("Austin, TX"));
}

#[test]
fn wrong_shape_is_an_error() {
    assert!(parse_feed(&gh(), "[]").is_err());
    assert!(parse_feed(&lv(), "{}").is_err());
    assert!(parse_feed(&lv(), "not json").is_err());
}

#[test]
fn feed_urls() {
    assert_eq!(
        gh().feed_url(),
        "https://boards-api.greenhouse.io/v1/boards/acme/jobs?content=true"
    );
    assert_eq!(
        lv().feed_url(),
        "https://api.lever.co/v0/postings/globex?mode=json"
    );
}

#[tokio::test]
async fn run_stores_once_and_survives_a_bad_board() {
    let db = Db::open_in_memory().await.unwrap();
    categories::create(&db, "Any", &categories::Criteria::default())
        .await
        .unwrap();
    let mut m = HashMap::new();
    m.insert(gh().feed_url(), Ok(GH.to_string()));
    m.insert(lv().feed_url(), Err("answered 404".to_string()));
    let f = Fake(m);
    let boards = [gh(), lv()];
    let a = run(&db, &f, &boards, "2026-11-01T10:00:00Z").await.unwrap();
    assert_eq!((a.boards_ok, a.new, a.duplicates), (1, 1, 0));
    assert_eq!(a.failures.len(), 1);
    assert!(a.failures[0].starts_with("Globex"));
    let b = run(&db, &f, &boards, "2026-11-02T10:00:00Z").await.unwrap();
    assert_eq!((b.new, b.duplicates), (0, 1));
    assert_eq!(postings::recent(&db, 10).await.unwrap().len(), 1);
}

#[tokio::test]
async fn boards_round_trip_and_reject_bad_tokens() {
    let db = Db::open_in_memory().await.unwrap();
    assert!(load_boards(&db).await.unwrap().is_empty());
    save_boards(&db, &[gh(), lv()]).await.unwrap();
    assert_eq!(load_boards(&db).await.unwrap(), vec![gh(), lv()]);
    let bad = Board {
        token: "a/../b".into(),
        ..gh()
    };
    assert!(save_boards(&db, &[bad]).await.is_err());
    let blank = Board {
        company: " ".into(),
        ..gh()
    };
    assert!(save_boards(&db, &[blank]).await.is_err());
}

#[test]
fn iso_dates() {
    assert_eq!(iso_from_secs(0), "1970-01-01T00:00:00Z");
    assert_eq!(iso_from_secs(1_784_000_000), "2026-07-14T03:33:20Z");
    assert_eq!(iso_from_secs(951_782_400), "2000-02-29T00:00:00Z");
}

async fn serve_once(body: Vec<u8>) -> String {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/feed", listener.local_addr().unwrap());
    tokio::spawn(async move {
        let (mut s, _) = listener.accept().await.unwrap();
        let mut buf = [0u8; 1024];
        let _ = s.read(&mut buf).await;
        let head = format!(
            "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
            body.len()
        );
        let _ = s.write_all(head.as_bytes()).await;
        let _ = s.write_all(&body).await;
    });
    url
}

#[tokio::test]
async fn a_feed_within_the_limit_is_read_and_one_over_it_is_refused() {
    let url = serve_once(b"{\"jobs\":[]}".to_vec()).await;
    let res = reqwest::get(&url).await.unwrap();
    assert_eq!(read_capped(res, 1024).await.unwrap(), "{\"jobs\":[]}");

    let url = serve_once(vec![b'x'; 2048]).await;
    let res = reqwest::get(&url).await.unwrap();
    let err = read_capped(res, 1024).await.unwrap_err();
    assert!(err.contains("too large"), "{err}");
}

#[test]
fn workday_tokens_are_checked() {
    assert_eq!(
        workday_parts("acme:5:External"),
        Some(("acme", "5", "External"))
    );
    assert_eq!(workday_parts("acme:x:External"), None);
    assert_eq!(workday_parts("acme:5:Ex/ternal"), None);
    assert_eq!(workday_parts("acme:5"), None);
}

#[test]
fn reads_a_workday_page() {
    let b = Board {
        kind: BoardKind::Workday,
        token: "acme:5:External".into(),
        company: "Acme".into(),
    };
    assert_eq!(
        b.feed_url(),
        "https://acme.wd5.myworkdayjobs.com/wday/cxs/acme/External/jobs"
    );
    assert!(b.page_body(20).unwrap().contains(r#""offset":20"#));
    let json = r#"{"total":2,"jobPostings":[
        {"title":"Analyst","externalPath":"/job/NY/Analyst_R1","locationsText":"New York"},
        {"title":"No path"}]}"#;
    let out = parse_feed(&b, json).unwrap();
    assert_eq!(out.len(), 1);
    assert_eq!(
        out[0].url,
        "https://acme.wd5.myworkdayjobs.com/en-US/External/job/NY/Analyst_R1"
    );
    assert_eq!(out[0].location.as_deref(), Some("New York"));
    assert_eq!(out[0].source, "workday");
}

struct Pages;
impl Fetcher for Pages {
    fn get(&self, _: String) -> FetchFuture {
        Box::pin(async { Err(Error::Other("no GET".into())) })
    }
    fn post_json(&self, _: String, body: String) -> FetchFuture {
        let offset: usize = if body.contains(r#""offset":20"#) {
            20
        } else {
            0
        };
        let n = if offset == 0 { 20 } else { 5 };
        let jobs: Vec<String> = (0..n)
            .map(|i| {
                format!(
                    r#"{{"title":"Job {}","externalPath":"/job/x/J{}"}}"#,
                    offset + i,
                    offset + i
                )
            })
            .collect();
        let out = format!(r#"{{"total":25,"jobPostings":[{}]}}"#, jobs.join(","));
        Box::pin(async move { Ok(out) })
    }
}

#[tokio::test]
async fn a_workday_board_is_read_page_by_page() {
    let b = Board {
        kind: BoardKind::Workday,
        token: "acme:5:External".into(),
        company: "Acme".into(),
    };
    let all = fetch_board(&Pages, &b).await.unwrap();
    assert_eq!(all.len(), 25);
}

fn board(kind: BoardKind, token: &str) -> Board {
    Board {
        kind,
        token: token.into(),
        company: "Acme".into(),
    }
}

#[test]
fn smartrecruiters_feed_parses_and_an_empty_answer_is_not_a_real_board() {
    let b = board(BoardKind::SmartRecruiters, "Acme");
    let body = r#"{"totalFound":1,"content":[{"id":"743999","name":"Data Analyst",
        "location":{"city":"Chicago","region":"IL","country":"us"}}]}"#;
    let v = parse_feed(&b, body).unwrap();
    assert_eq!(v[0].url, "https://jobs.smartrecruiters.com/Acme/743999");
    assert_eq!(v[0].location.as_deref(), Some("Chicago, IL, us"));
    assert!(looks_real(&b, body));
    let empty = r#"{"totalFound":0,"content":[]}"#;
    assert!(parse_feed(&b, empty).unwrap().is_empty());
    assert!(!looks_real(&b, empty));
    assert!(b.feed_url().ends_with("/companies/Acme/postings?limit=100"));
}

#[test]
fn workable_feed_parses() {
    let b = board(BoardKind::Workable, "acme");
    let v = parse_feed(
        &b,
        r#"{"name":"Acme","jobs":[{"title":"Nurse","url":"https://apply.workable.com/j/ABC","city":"Reno","state":"Nevada","country":"United States","description":"<p>Care &amp; heal</p>"}]}"#,
    )
    .unwrap();
    assert_eq!(v[0].title, "Nurse");
    assert_eq!(
        v[0].location.as_deref(),
        Some("Reno, Nevada, United States")
    );
    assert_eq!(v[0].body.as_deref(), Some("Care & heal"));
    assert_eq!(
        b.feed_url(),
        "https://apply.workable.com/api/v1/widget/accounts/acme?details=true"
    );
}

#[test]
fn recruitee_feed_parses() {
    let b = board(BoardKind::Recruitee, "acme");
    let v = parse_feed(
        &b,
        r#"{"offers":[{"title":"Chef","careers_url":"https://acme.recruitee.com/o/chef","location":"Denver, CO"}]}"#,
    )
    .unwrap();
    assert_eq!(v[0].url, "https://acme.recruitee.com/o/chef");
    assert_eq!(b.feed_url(), "https://acme.recruitee.com/api/offers/");
}

#[test]
fn bamboohr_feed_parses_numeric_and_text_ids() {
    let b = board(BoardKind::Bamboohr, "acme");
    let v = parse_feed(
        &b,
        r#"{"result":[{"id":"12","jobOpeningName":"Driver","location":{"city":"Boise","state":"ID"}},{"id":7,"jobOpeningName":"Clerk","location":{}}]}"#,
    )
    .unwrap();
    assert_eq!(v[0].url, "https://acme.bamboohr.com/careers/12");
    assert_eq!(v[0].location.as_deref(), Some("Boise, ID"));
    assert_eq!(v[1].url, "https://acme.bamboohr.com/careers/7");
    assert_eq!(v[1].location, None);
}

#[test]
fn breezy_and_pinpoint_feeds_parse() {
    let v = parse_feed(
        &board(BoardKind::Breezy, "acme"),
        r#"[{"name":"Barista","url":"https://acme.breezy.hr/p/1-barista","location":{"name":"Dothan, AL"}}]"#,
    )
    .unwrap();
    assert_eq!(
        (v[0].title.as_str(), v[0].location.as_deref()),
        ("Barista", Some("Dothan, AL"))
    );
    let v = parse_feed(
        &board(BoardKind::Pinpoint, "acme"),
        r#"{"data":[{"title":"Planner","url":"https://acme.pinpointhq.com/en/postings/x","location":{"name":"Remote"}}]}"#,
    )
    .unwrap();
    assert_eq!(v[0].title, "Planner");
    assert!(parse_feed(&board(BoardKind::Pinpoint, "acme"), "[]").is_err());
}

#[test]
fn rippling_joins_the_places_of_one_job() {
    let v = parse_feed(
        &board(BoardKind::Rippling, "acme"),
        r#"[{"name":"AE","url":"https://ats.rippling.com/acme/jobs/1","workLocation":{"label":"RI"}},
            {"name":"AE","url":"https://ats.rippling.com/acme/jobs/1","workLocation":{"label":"AL"}},
            {"name":"AE","url":"https://ats.rippling.com/acme/jobs/1","workLocation":{"label":"AL"}},
            {"name":"CFO","url":"https://ats.rippling.com/acme/jobs/2","workLocation":{"label":"NY"}}]"#,
    )
    .unwrap();
    assert_eq!(v.len(), 2);
    assert_eq!(v[0].location.as_deref(), Some("RI; AL"));
}

#[test]
fn every_board_system_round_trips_its_name() {
    for k in BoardKind::ALL {
        assert_eq!(BoardKind::parse(k.as_str()), Some(k));
    }
    assert_eq!(BoardKind::parse("taleo"), None);
}

#[test]
fn teamtailor_rss_parses() {
    let b = board(BoardKind::Teamtailor, "acme");
    let rss = r#"<?xml version="1.0"?><rss version="2.0" xmlns:tt="https://teamtailor.com/locations"><channel><title>Acme</title>
    <item><title>Sales Rep &amp; Closer</title><description>&lt;p&gt;Sell things&lt;/p&gt;</description>
    <link>https://acme.teamtailor.com/jobs/1-sales</link>
    <tt:locations><tt:location><tt:name>HQ</tt:name><tt:city>Chicago</tt:city><tt:country>United States</tt:country></tt:location></tt:locations></item>
    <item><title></title><link>https://acme.teamtailor.com/jobs/2</link></item></channel></rss>"#;
    let v = parse_feed(&b, rss).unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].title, "Sales Rep & Closer");
    assert_eq!(v[0].url, "https://acme.teamtailor.com/jobs/1-sales");
    assert_eq!(v[0].location.as_deref(), Some("Chicago, United States"));
    assert_eq!(v[0].body.as_deref(), Some("Sell things"));
    assert!(parse_feed(&b, "<html>404</html>").is_err());
    assert_eq!(b.feed_url(), "https://acme.teamtailor.com/jobs.rss");
}

#[test]
fn personio_xml_parses() {
    let b = board(BoardKind::Personio, "acme");
    let xml = r#"<?xml version="1.0"?><workzag-jobs><position><id>29</id><office>Berlin</office>
    <name>Account Manager (d/f/m)</name><jobDescriptions><jobDescription><name>Tasks</name>
    <value><![CDATA[<p>Talk to <b>customers</b></p>]]></value></jobDescription></jobDescriptions>
    <applyUrl>https://acme.jobs.personio.de/job/29</applyUrl></position>
    <position><id>30</id><name>Driver</name></position></workzag-jobs>"#;
    let v = parse_feed(&b, xml).unwrap();
    assert_eq!(v.len(), 2);
    assert_eq!(v[0].url, "https://acme.jobs.personio.de/job/29");
    assert_eq!(v[0].location.as_deref(), Some("Berlin"));
    assert_eq!(v[0].body.as_deref(), Some("Talk to customers"));
    assert_eq!(v[1].url, "https://acme.jobs.personio.de/job/30");
    assert!(parse_feed(&b, "{}").is_err());
}

#[tokio::test]
async fn run_keeps_only_jobs_that_fit_a_job_type() {
    let db = Db::open_in_memory().await.unwrap();
    let mut m = HashMap::new();
    m.insert(gh().feed_url(), Ok(GH.to_string()));
    let f = Fake(m);
    // No job type: nothing fits, so nothing is stored.
    let a = run(&db, &f, &[gh()], "2026-11-01T10:00:00Z").await.unwrap();
    assert_eq!((a.new, a.filtered > 0), (0, true));
    assert!(postings::recent(&db, 10).await.unwrap().is_empty());
    // A job type that matches no title: still nothing.
    categories::create(
        &db,
        "Welding",
        &categories::Criteria {
            titles: vec!["welder".into()],
            ..categories::Criteria::default()
        },
    )
    .await
    .unwrap();
    let b = run(&db, &f, &[gh()], "2026-11-02T10:00:00Z").await.unwrap();
    assert_eq!(b.new, 0);
}

#[test]
fn gem_feed_parses_and_reads_the_public_api() {
    let b = board(BoardKind::Gem, "acme");
    assert_eq!(
        b.feed_url(),
        "https://api.gem.com/job_board/v0/acme/job_posts/"
    );
    let v = parse_feed(
        &b,
        r#"[{"title":"Engineering Manager","absolute_url":"https://jobs.gem.com/acme/abc",
            "location":{"name":"San Francisco, United States"},"content_plain":"Lead the team."},
            {"title":"","absolute_url":"https://jobs.gem.com/acme/def"}]"#,
    )
    .unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(v[0].url, "https://jobs.gem.com/acme/abc");
    assert_eq!(
        v[0].location.as_deref(),
        Some("San Francisco, United States")
    );
    assert_eq!(v[0].body.as_deref(), Some("Lead the team."));
    assert_eq!(v[0].source, "gem");
    assert!(parse_feed(&b, "{}").is_err());
}

#[test]
fn oracle_tokens_are_checked() {
    assert_eq!(
        oracle_parts("acme.fa.us2.oraclecloud.com:CX_1001"),
        Some(("acme.fa.us2.oraclecloud.com", "CX_1001"))
    );
    assert_eq!(oracle_parts("evil.example.com:CX_1"), None);
    assert_eq!(oracle_parts("acme.oraclecloud.com:CX/1"), None);
    assert_eq!(oracle_parts("acme.oraclecloud.com"), None);
    assert_eq!(oracle_parts("acme.oraclecloud.com/x:CX_1"), None);
}

const ORACLE: &str = r#"{"items":[{"TotalJobsCount":1,"requisitionList":[
 {"Id":"342835","Title":"Network Developer","PrimaryLocation":"Nashville, TN, United States",
  "ShortDescriptionStr":"Build networks."},{"Id":"","Title":"No id"}]}],"hasMore":false}"#;

#[test]
fn oracle_feed_parses_into_job_pages() {
    let b = board(BoardKind::Oracle, "acme.fa.us2.oraclecloud.com:CX_1001");
    let v = parse_feed(&b, ORACLE).unwrap();
    assert_eq!(v.len(), 1);
    assert_eq!(
        v[0].url,
        "https://acme.fa.us2.oraclecloud.com/hcmUI/CandidateExperience/en/sites/CX_1001/job/342835"
    );
    assert_eq!(
        v[0].location.as_deref(),
        Some("Nashville, TN, United States")
    );
    assert!(b
        .feed_url()
        .contains("siteNumber=CX_1001,limit=100,offset=0"));
    let bad = board(BoardKind::Oracle, "nope");
    assert!(parse_feed(&bad, ORACLE).is_err());
    assert_eq!(bad.feed_url(), "");
}

struct OraclePages;
impl Fetcher for OraclePages {
    fn get(&self, url: String) -> FetchFuture {
        let more = url.contains("offset=0");
        let id = if more { "1" } else { "2" };
        let out = format!(
            r#"{{"items":[{{"requisitionList":[{{"Id":"{id}","Title":"Job {id}"}}]}}],"hasMore":{more}}}"#
        );
        Box::pin(async move { Ok(out) })
    }
}

#[tokio::test]
async fn an_oracle_board_is_read_page_by_page() {
    let b = board(BoardKind::Oracle, "acme.fa.us2.oraclecloud.com:CX_1001");
    let all = fetch_board(&OraclePages, &b).await.unwrap();
    assert_eq!(all.len(), 2);
}
