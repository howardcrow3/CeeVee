use super::*;
use crate::categories::{self, Criteria};
use std::collections::{HashMap, HashSet};

struct Fake(HashMap<String, std::result::Result<String, String>>);
impl Fetcher for Fake {
    fn get(&self, url: String) -> sources::FetchFuture {
        // The open remote-job feeds find nothing here; they have their own tests.
        let remote = match url.as_str() {
            "https://remoteok.com/api" => Some("[]"),
            "https://weworkremotely.com/remote-jobs.rss" => Some("<rss></rss>"),
            u if u.starts_with("https://himalayas.app/") => Some(r#"{"jobs":[]}"#),
            "https://dl.turtlebox.studio/feeds/usajobs.json" => Some(r#"{"jobs":[]}"#),
            _ => None,
        };
        let r = match remote {
            Some(body) => Ok(body.to_string()),
            None => self
                .0
                .get(&url)
                .cloned()
                .unwrap_or_else(|| Err("not found".into())),
        };
        Box::pin(async move { r.map_err(ceevee_core::Error::Other) })
    }
    fn post_mcp(
        &self,
        _url: String,
        _body: String,
        _bearer: Option<String>,
    ) -> sources::FetchFuture {
        // The job-site connectors find nothing here; they have their own tests.
        Box::pin(async {
            Ok(r#"{"result":{"content":[{"type":"text","text":"{}"}]}}"#.to_string())
        })
    }
}

fn gh_feed(url_id: u32, title: &str) -> String {
    format!(
        r#"{{"jobs":[{{"title":"{title}","absolute_url":"https://boards.greenhouse.io/x/jobs/{url_id}",
        "location":{{"name":"Remote, US"}},"content":"Own the roadmap"}}]}}"#
    )
}

fn feed_url(token: &str) -> String {
    Board {
        kind: BoardKind::Greenhouse,
        token: token.into(),
        company: token.into(),
    }
    .feed_url()
}

#[test]
fn the_list_is_clean() {
    let all = boards();
    assert!(all.len() >= 20);
    let mut seen = HashSet::new();
    for b in &all {
        assert!(
            b.token
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'),
            "{}",
            b.token
        );
        assert!(!b.company.is_empty());
        assert!(
            seen.insert(format!("{:?}:{}", b.kind, b.token)),
            "duplicate {}",
            b.token
        );
    }
}

#[tokio::test]
async fn first_search_finds_jobs_with_no_boards_added() {
    let db = Db::open_in_memory().await.unwrap();
    set_enabled(&db, true).await.unwrap();
    categories::create(
        &db,
        "Product",
        &Criteria {
            titles: vec!["product manager".into()],
            ..Criteria::default()
        },
    )
    .await
    .unwrap();
    let mut m = HashMap::new();
    m.insert(feed_url("stripe"), Ok(gh_feed(1, "Product Manager")));
    let s = run_all(&db, &Fake(m), "2026-11-26T00:00:00Z")
        .await
        .unwrap();
    assert_eq!(s.new, 1);
    assert!(s.boards_ok >= 1);
    // A dead starter board is not shown to the person as a failure.
    assert!(s.failures.is_empty());
}

#[tokio::test]
async fn own_board_failures_are_still_reported() {
    let db = Db::open_in_memory().await.unwrap();
    categories::create(&db, "Any", &Criteria::default())
        .await
        .unwrap();
    sources::save_boards(
        &db,
        &[Board {
            kind: BoardKind::Greenhouse,
            token: "mine".into(),
            company: "Mine".into(),
        }],
    )
    .await
    .unwrap();
    let s = run_all(&db, &Fake(HashMap::new()), "2026-11-26T00:00:00Z")
        .await
        .unwrap();
    assert_eq!(s.failures.len(), 1);
    assert!(s.failures[0].starts_with("Mine"));
}

#[tokio::test]
async fn is_off_until_turned_on() {
    let db = Db::open_in_memory().await.unwrap();
    assert!(!is_enabled(&db).await.unwrap());
    categories::create(&db, "Any", &Criteria::default())
        .await
        .unwrap();
    let mut m = HashMap::new();
    m.insert(feed_url("stripe"), Ok(gh_feed(1, "Product Manager")));
    let s = run_all(&db, &Fake(m), "2026-11-26T00:00:00Z")
        .await
        .unwrap();
    assert_eq!(s.new, 0);
    set_enabled(&db, true).await.unwrap();
    assert!(is_enabled(&db).await.unwrap());
}

#[tokio::test]
async fn a_watched_company_only_adds_jobs_that_fit_a_job_type() {
    let db = Db::open_in_memory().await.unwrap();
    let c = crate::companies::watch(&db, "Acme Inc").await.unwrap();
    crate::companies::set_board(&db, c.id, Some((BoardKind::Greenhouse, "acme")))
        .await
        .unwrap();
    let mut m = HashMap::new();
    m.insert(feed_url("acme"), Ok(gh_feed(7, "Designer")));
    // Watching alone is not enough to search.
    assert!(!has_criteria(&db).await.unwrap());
    let s = run_all(&db, &Fake(m.clone()), "2026-11-30T00:00:00Z")
        .await
        .unwrap();
    assert_eq!(s.new, 0);
    categories::create(
        &db,
        "Design",
        &Criteria {
            titles: vec!["designer".into()],
            ..Criteria::default()
        },
    )
    .await
    .unwrap();
    m.insert(feed_url("acme"), Ok(gh_feed(8, "Welder")));
    let s = run_all(&db, &Fake(m.clone()), "2026-11-30T00:00:00Z")
        .await
        .unwrap();
    assert_eq!((s.new, s.filtered), (0, 1));
    m.insert(feed_url("acme"), Ok(gh_feed(7, "Designer")));
    let s = run_all(&db, &Fake(m), "2026-11-30T00:00:00Z")
        .await
        .unwrap();
    assert_eq!(s.new, 1);
    let rows = crate::postings::recent(&db, 10).await.unwrap();
    assert_eq!(rows[0].company.as_deref(), Some("Acme Inc"));
}

#[tokio::test]
async fn a_board_the_person_added_is_not_searched_twice() {
    let db = Db::open_in_memory().await.unwrap();
    categories::create(&db, "Any", &Criteria::default())
        .await
        .unwrap();
    sources::save_boards(
        &db,
        &[Board {
            kind: BoardKind::Greenhouse,
            token: "Stripe".into(),
            company: "Stripe Inc".into(),
        }],
    )
    .await
    .unwrap();
    let mut m = HashMap::new();
    m.insert(feed_url("Stripe"), Ok(gh_feed(1, "Product Manager")));
    let s = run_all(&db, &Fake(m), "2026-11-26T00:00:00Z")
        .await
        .unwrap();
    assert_eq!(s.new, 1);
    assert_eq!(s.duplicates, 0);
}

#[tokio::test]
async fn nothing_is_searched_without_a_job_type() {
    let db = Db::open_in_memory().await.unwrap();
    sources::save_boards(
        &db,
        &[Board {
            kind: BoardKind::Greenhouse,
            token: "mine".into(),
            company: "Mine".into(),
        }],
    )
    .await
    .unwrap();
    let mut m = HashMap::new();
    m.insert(feed_url("stripe"), Ok(gh_feed(1, "Product Manager")));
    m.insert(feed_url("mine"), Ok(gh_feed(2, "Engineer")));
    assert!(!has_criteria(&db).await.unwrap());
    let s = run_all(&db, &Fake(m), "2026-11-26T00:00:00Z")
        .await
        .unwrap();
    assert_eq!((s.new, s.boards_ok), (0, 0));
    assert_eq!(postings_count(&db).await, 0);
}

async fn postings_count(db: &Db) -> usize {
    crate::postings::recent(db, 10).await.unwrap().len()
}

#[tokio::test]
async fn the_migration_turns_hand_added_boards_into_watched_companies() {
    // Simulate a database from before the migration: boards in the settings table.
    let db = Db::open_in_memory().await.unwrap();
    sqlx::query("INSERT INTO company (name) VALUES ('Acme')")
        .execute(db.pool())
        .await
        .unwrap();
    sqlx::query("INSERT INTO setting (key, value) VALUES ('search.boards', ?)")
        .bind(r#"[{"kind":"lever","token":"acme","company":"ACME"},{"kind":"greenhouse","token":"newco","company":"NewCo"}]"#)
        .execute(db.pool())
        .await
        .unwrap();
    let sql = include_str!("../../../ceevee-db/migrations/0010_company_board.sql");
    // The column already exists in a fresh database, so only run the data steps.
    let data = sql.split_once("board_token TEXT;").unwrap().1;
    for stmt in data.split(';').map(str::trim).filter(|s| !s.is_empty()) {
        let stmt: String = stmt
            .lines()
            .filter(|l| !l.trim_start().starts_with("--"))
            .collect::<Vec<_>>()
            .join("\n");
        if stmt.trim().is_empty() {
            continue;
        }
        sqlx::query(&stmt).execute(db.pool()).await.unwrap();
    }
    let boards = crate::companies::watched_boards(&db).await.unwrap();
    assert_eq!(boards.len(), 2);
    assert!(boards
        .iter()
        .any(|b| b.company == "Acme" && b.kind == BoardKind::Lever));
    assert!(sources::load_boards(&db).await.unwrap().is_empty());
}
