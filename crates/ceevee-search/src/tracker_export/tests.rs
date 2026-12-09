use super::*;
use crate::tracker_import;
use crate::tracking::Status;

#[tokio::test]
async fn an_empty_tracker_exports_only_the_header() {
    let db = Db::open_in_memory().await.unwrap();
    let text = export_csv(&db).await.unwrap();
    assert_eq!(text.trim(), HEADER.join(","));
}

#[tokio::test]
async fn exports_each_application_and_imports_back_without_loss() {
    let db = Db::open_in_memory().await.unwrap();
    let now = "2026-12-01T10:00:00Z";
    tracking::add_manual_with(
        &db,
        "Acme, Inc.",
        "Senior \"Analyst\"",
        Status::Interview,
        now,
        Some("https://x.test/1"),
        Some("Columbus"),
    )
    .await
    .unwrap();
    tracking::add_manual(&db, "Globex", "Planner", Status::Rejected, now)
        .await
        .unwrap();
    let first = tracking::list(&db, &tracking::Filter::default())
        .await
        .unwrap()[0]
        .id;
    tracking::set_plan(
        &db,
        first,
        &tracking::Plan {
            deadline: Some("2026-12-31".into()),
            follow_up_on: Some("2026-12-10".into()),
            excitement: Some(5),
        },
    )
    .await
    .unwrap();
    let text = export_csv(&db).await.unwrap();
    assert!(text.contains(",2026-12-31,2026-12-10,5,"), "{text}");
    let rows = tracker_import::parse_csv(&text).unwrap();
    assert_eq!(rows.len(), 2);
    let acme = rows.iter().find(|r| r.company == "Acme, Inc.").unwrap();
    assert_eq!(acme.title, "Senior \"Analyst\"");
    assert_eq!(acme.status, Status::Interview);
    assert_eq!(acme.url.as_deref(), Some("https://x.test/1"));
    assert_eq!(acme.location.as_deref(), Some("Columbus"));
    let globex = rows.iter().find(|r| r.company == "Globex").unwrap();
    assert_eq!(globex.status, Status::Rejected);
    // A job added by hand has no real address, so none is written.
    assert_eq!(globex.url, None);

    // Importing the exported file into the same tracker adds nothing.
    let s = tracker_import::import(&db, &rows, now).await.unwrap();
    assert_eq!((s.added, s.existing, s.skipped), (0, 2, 0));
}

#[tokio::test]
async fn text_that_looks_like_a_formula_is_guarded() {
    let db = Db::open_in_memory().await.unwrap();
    tracking::add_manual(
        &db,
        "=cmd|' /C calc'!A0",
        "+Boss",
        Status::Sent,
        "2026-12-01T10:00:00Z",
    )
    .await
    .unwrap();
    let text = export_csv(&db).await.unwrap();
    let line = text.lines().nth(1).unwrap();
    assert!(line.starts_with("'=cmd"), "{line}");
    assert!(line.contains(",'+Boss,"), "{line}");
}

#[test]
fn cell_guard_leaves_normal_text_alone() {
    assert_eq!(cell("Acme"), "Acme");
    assert_eq!(cell(""), "");
    assert_eq!(cell("@home"), "'@home");
}
