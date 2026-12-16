use super::*;
use crate::categories::{self, Criteria};
use crate::postings::{self, NewPosting};

const T: &str = "2026-12-16T00:00:00Z";

fn posting(source: &str, n: u32, title: &str) -> NewPosting {
    NewPosting {
        source: source.into(),
        url: format!("https://x/{n}"),
        company: "Acme".into(),
        title: title.into(),
        ..NewPosting::default()
    }
}

async fn count(db: &Db) -> usize {
    postings::recent(db, 100).await.unwrap().len()
}

#[tokio::test]
async fn cleanup_removes_only_unmatched_board_jobs_and_runs_once() {
    let db = Db::open_in_memory().await.unwrap();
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
    postings::ingest(&db, &posting("greenhouse", 1, "Product Manager"), T)
        .await
        .unwrap();
    postings::ingest(&db, &posting("greenhouse", 2, "Welder"), T)
        .await
        .unwrap();
    postings::ingest(
        &db,
        &NewPosting {
            company: "Other".into(),
            ..posting("manual", 3, "Welder")
        },
        T,
    )
    .await
    .unwrap();
    assert_eq!(cleanup_once(&db).await.unwrap(), Some(1));
    assert_eq!(count(&db).await, 2);
    assert_eq!(cleanup_once(&db).await.unwrap(), None);
}

#[tokio::test]
async fn with_no_job_type_every_crawled_job_is_noise() {
    let db = Db::open_in_memory().await.unwrap();
    postings::ingest(&db, &posting("lever", 1, "Welder"), T)
        .await
        .unwrap();
    assert_eq!(purge_unmatched(&db).await.unwrap(), 1);
}

#[tokio::test]
async fn a_job_you_applied_to_is_kept() {
    let db = Db::open_in_memory().await.unwrap();
    let postings::Ingest::New(id) = postings::ingest(&db, &posting("greenhouse", 1, "Welder"), T)
        .await
        .unwrap()
    else {
        panic!()
    };
    sqlx::query("INSERT INTO application (posting_id) VALUES (?)")
        .bind(id)
        .execute(db.pool())
        .await
        .unwrap();
    assert_eq!(purge_unmatched(&db).await.unwrap(), 0);
}

#[test]
fn core_titles_drop_levels_and_tails() {
    assert_eq!(
        core_title("Senior Product Manager, Growth").as_deref(),
        Some("product manager")
    );
    assert_eq!(
        core_title("Sr. Data Analyst (Remote)").as_deref(),
        Some("data analyst")
    );
    assert_eq!(
        core_title("Vice President of Strategic Initiatives and Operations Excellence"),
        None
    );
}

#[tokio::test]
async fn suggests_from_mail_applications_and_profile() {
    let db = Db::open_in_memory().await.unwrap();
    postings::ingest(&db, &posting("email", 1, "Senior Product Manager"), T)
        .await
        .unwrap();
    postings::ingest(&db, &posting("email", 2, "Product Manager, Growth"), T)
        .await
        .unwrap();
    postings::ingest(&db, &posting("email", 5, "Product Manager II"), T)
        .await
        .unwrap();
    postings::ingest(&db, &posting("email", 3, "Data Analyst"), T)
        .await
        .unwrap();
    postings::ingest(&db, &posting("greenhouse", 4, "Welder"), T)
        .await
        .unwrap();
    sqlx::query("INSERT INTO profile (id, headline) VALUES (1, 'Senior Data Analyst')")
        .execute(db.pool())
        .await
        .unwrap();
    let s = suggest_job_types(&db).await.unwrap();
    assert_eq!(s[0].title, "product manager");
    assert_eq!(s[0].name, "Product Manager");
    assert!(s[0].why.contains("3 jobs from your mail"));
    assert!(s
        .iter()
        .any(|x| x.title == "data analyst" && x.why.contains("your profile")));
    assert!(!s.iter().any(|x| x.title == "welder"));
}

#[tokio::test]
async fn covered_titles_are_not_suggested_again() {
    let db = Db::open_in_memory().await.unwrap();
    postings::ingest(&db, &posting("email", 1, "Product Manager"), T)
        .await
        .unwrap();
    categories::create(
        &db,
        "PM",
        &Criteria {
            titles: vec!["product manager".into()],
            ..Criteria::default()
        },
    )
    .await
    .unwrap();
    assert!(suggest_job_types(&db).await.unwrap().is_empty());
}
