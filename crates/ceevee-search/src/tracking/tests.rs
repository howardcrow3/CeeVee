use super::*;

async fn app(db: &Db) -> Application {
    create(db, &NewApplication::default(), "2026-10-01T09:00:00Z")
        .await
        .unwrap()
}

#[tokio::test]
async fn new_applications_are_drafts_with_a_history() {
    let db = Db::open_in_memory().await.unwrap();
    let a = app(&db).await;
    assert_eq!(a.status, Status::Draft);
    let h = history(&db, a.id).await.unwrap();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].from, None);
    assert_eq!(h[0].to, Status::Draft);
}

#[tokio::test]
async fn status_changes_are_recorded_and_stamp_applied_at_once() {
    let db = Db::open_in_memory().await.unwrap();
    let a = app(&db).await;
    let a = set_status(
        &db,
        a.id,
        Status::Sent,
        Cause::Autofill,
        "2026-11-01T10:00:00Z",
    )
    .await
    .unwrap();
    assert_eq!(a.applied_at.as_deref(), Some("2026-11-01T10:00:00Z"));
    set_status(
        &db,
        a.id,
        Status::Screening,
        Cause::Email,
        "2026-11-03T10:00:00Z",
    )
    .await
    .unwrap();
    let h = history(&db, a.id).await.unwrap();
    assert_eq!(h.len(), 3);
    assert_eq!(h[2].from, Some(Status::Sent));
    assert_eq!(h[2].cause, "email");
}

#[tokio::test]
async fn invalid_moves_are_refused() {
    let db = Db::open_in_memory().await.unwrap();
    let a = app(&db).await;
    let now = "2026-11-01T10:00:00Z";
    // Cannot accept before an offer, or "move" to the same status.
    assert!(set_status(&db, a.id, Status::Accepted, Cause::Manual, now)
        .await
        .is_err());
    assert!(set_status(&db, a.id, Status::Draft, Cause::Manual, now)
        .await
        .is_err());
    set_status(&db, a.id, Status::Offer, Cause::Manual, now)
        .await
        .unwrap();
    set_status(&db, a.id, Status::Accepted, Cause::Manual, now)
        .await
        .unwrap();
    // A closed application can be reopened only as draft or sent.
    assert!(set_status(&db, a.id, Status::Interview, Cause::Manual, now)
        .await
        .is_err());
    set_status(&db, a.id, Status::Sent, Cause::Manual, now)
        .await
        .unwrap();
    assert!(set_status(&db, 9999, Status::Sent, Cause::Manual, now)
        .await
        .is_err());
}

#[tokio::test]
async fn list_filters_and_orders_by_board_position() {
    let db = Db::open_in_memory().await.unwrap();
    let a = app(&db).await;
    let b = app(&db).await;
    let c = app(&db).await;
    let now = "2026-11-01T10:00:00Z";
    set_status(&db, c.id, Status::Sent, Cause::Manual, now)
        .await
        .unwrap();
    let drafts = list(
        &db,
        &Filter {
            status: Some(Status::Draft),
            ..Filter::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(
        drafts.iter().map(|x| x.id).collect::<Vec<_>>(),
        vec![a.id, b.id]
    );
    reorder(&db, Status::Draft, &[b.id, a.id]).await.unwrap();
    let drafts = list(
        &db,
        &Filter {
            status: Some(Status::Draft),
            ..Filter::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(
        drafts.iter().map(|x| x.id).collect::<Vec<_>>(),
        vec![b.id, a.id]
    );
    // An id from another column is refused.
    assert!(reorder(&db, Status::Draft, &[c.id]).await.is_err());
}

#[tokio::test]
async fn reminders_find_quiet_open_applications_only() {
    let db = Db::open_in_memory().await.unwrap();
    let quiet = app(&db).await;
    let fresh = app(&db).await;
    let closed = app(&db).await;
    let draft = app(&db).await;
    set_status(
        &db,
        quiet.id,
        Status::Sent,
        Cause::Manual,
        "2026-10-20T10:00:00Z",
    )
    .await
    .unwrap();
    set_status(
        &db,
        fresh.id,
        Status::Sent,
        Cause::Manual,
        "2026-11-08T10:00:00Z",
    )
    .await
    .unwrap();
    set_status(
        &db,
        closed.id,
        Status::Sent,
        Cause::Manual,
        "2026-10-01T10:00:00Z",
    )
    .await
    .unwrap();
    set_status(
        &db,
        closed.id,
        Status::Rejected,
        Cause::Email,
        "2026-10-02T10:00:00Z",
    )
    .await
    .unwrap();
    let r = reminders(&db, "2026-11-11T10:00:00Z", 7).await.unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].application_id, quiet.id);
    assert_eq!(r[0].quiet_days, 22);
    let _ = draft;
}

#[tokio::test]
async fn next_interview_can_be_set_and_cleared() {
    let db = Db::open_in_memory().await.unwrap();
    let a = app(&db).await;
    set_next_interview(&db, a.id, Some("2026-11-20T15:00:00Z"))
        .await
        .unwrap();
    assert_eq!(
        get(&db, a.id).await.unwrap().next_interview_at.as_deref(),
        Some("2026-11-20T15:00:00Z")
    );
    set_next_interview(&db, a.id, None).await.unwrap();
    assert_eq!(get(&db, a.id).await.unwrap().next_interview_at, None);
}

#[tokio::test]
async fn adding_by_hand_creates_company_posting_and_status() {
    let db = Db::open_in_memory().await.unwrap();
    let a = add_manual(
        &db,
        " Acme Robotics ",
        "Product Manager",
        Status::Sent,
        "2026-11-23T10:00:00Z",
    )
    .await
    .unwrap();
    assert_eq!(a.status, Status::Sent);
    assert_eq!(a.applied_at.as_deref(), Some("2026-11-23T10:00:00Z"));
    let p = crate::postings::get(&db, a.posting_id.unwrap())
        .await
        .unwrap();
    assert_eq!(p.title, "Product Manager");
    let c = crate::companies::get(&db, p.company_id.unwrap())
        .await
        .unwrap();
    assert_eq!(c.name, "Acme Robotics");
}

#[tokio::test]
async fn adding_by_hand_needs_company_and_title() {
    let db = Db::open_in_memory().await.unwrap();
    assert!(
        add_manual(&db, "", "PM", Status::Draft, "2026-11-23T10:00:00Z")
            .await
            .is_err()
    );
    assert!(
        add_manual(&db, "Acme", "  ", Status::Draft, "2026-11-23T10:00:00Z")
            .await
            .is_err()
    );
}

#[tokio::test]
async fn adding_by_hand_can_start_at_interview() {
    let db = Db::open_in_memory().await.unwrap();
    let a = add_manual(&db, "Acme", "PM", Status::Interview, "2026-11-23T10:00:00Z")
        .await
        .unwrap();
    assert_eq!(a.status, Status::Interview);
}

#[tokio::test]
async fn the_plan_is_saved_checked_and_cleared() {
    let db = Db::open_in_memory().await.unwrap();
    let a = app(&db).await;
    assert_eq!(
        (a.deadline, a.follow_up_on, a.excitement),
        (None, None, None)
    );
    let a = set_plan(
        &db,
        a.id,
        &Plan {
            deadline: Some("2026-12-31".into()),
            follow_up_on: Some(" 2026-12-10 ".into()),
            excitement: Some(4),
        },
    )
    .await
    .unwrap();
    assert_eq!(a.deadline.as_deref(), Some("2026-12-31"));
    assert_eq!(a.follow_up_on.as_deref(), Some("2026-12-10"));
    assert_eq!(a.excitement, Some(4));
    for bad in [
        Plan {
            deadline: Some("31/12/2026".into()),
            ..Plan::default()
        },
        Plan {
            follow_up_on: Some("2026-02-30".into()),
            ..Plan::default()
        },
        Plan {
            excitement: Some(0),
            ..Plan::default()
        },
        Plan {
            excitement: Some(6),
            ..Plan::default()
        },
    ] {
        assert!(set_plan(&db, a.id, &bad).await.is_err(), "{bad:?}");
    }
    // A bad value changes nothing.
    assert_eq!(get(&db, a.id).await.unwrap().excitement, Some(4));
    let a = set_plan(
        &db,
        a.id,
        &Plan {
            deadline: Some(String::new()),
            ..Plan::default()
        },
    )
    .await
    .unwrap();
    assert_eq!(
        (a.deadline, a.follow_up_on, a.excitement),
        (None, None, None)
    );
    assert!(set_plan(&db, 999, &Plan::default()).await.is_err());
}

#[tokio::test]
async fn due_lists_follow_ups_and_near_deadlines_soonest_first() {
    let db = Db::open_in_memory().await.unwrap();
    let (a, b, c, d) = (
        app(&db).await,
        app(&db).await,
        app(&db).await,
        app(&db).await,
    );
    let plan = |deadline: Option<&str>, follow: Option<&str>| Plan {
        deadline: deadline.map(Into::into),
        follow_up_on: follow.map(Into::into),
        excitement: None,
    };
    set_plan(&db, a.id, &plan(None, Some("2026-12-08")))
        .await
        .unwrap(); // overdue follow-up
    set_plan(&db, b.id, &plan(Some("2026-12-11"), Some("2026-12-20")))
        .await
        .unwrap(); // deadline soon, follow-up later
    set_plan(&db, c.id, &plan(Some("2027-01-30"), None))
        .await
        .unwrap(); // deadline far off
    set_plan(&db, d.id, &plan(Some("2026-12-09"), Some("2026-12-09")))
        .await
        .unwrap();
    // A closed application is never due.
    set_status(
        &db,
        d.id,
        Status::Sent,
        Cause::Manual,
        "2026-12-01T00:00:00Z",
    )
    .await
    .unwrap();
    set_status(
        &db,
        d.id,
        Status::Withdrawn,
        Cause::Manual,
        "2026-12-02T00:00:00Z",
    )
    .await
    .unwrap();
    let due = due(&db, "2026-12-09", 3).await.unwrap();
    let got: Vec<(i64, DueKind, i64)> = due
        .iter()
        .map(|x| (x.application_id, x.kind, x.days))
        .collect();
    assert_eq!(
        got,
        vec![(a.id, DueKind::FollowUp, -1), (b.id, DueKind::Deadline, 2)]
    );
}

#[tokio::test]
async fn provenance_and_renaming() {
    let db = Db::open_in_memory().await.unwrap();
    let a = add_manual(
        &db,
        "Acme",
        "Role not stated",
        Status::Sent,
        "2026-11-23T10:00:00Z",
    )
    .await
    .unwrap();
    let (origin, review, last) = provenance(&db, a.id, &a.created_at).await;
    assert_eq!((origin.as_str(), review.as_str()), ("manual", "confirmed"));
    assert!(!last.is_empty());
    set_title(&db, a.id, "Product Manager").await.unwrap();
    let id = get(&db, a.id).await.unwrap().posting_id.unwrap();
    assert_eq!(
        crate::postings::get(&db, id).await.unwrap().title,
        "Product Manager"
    );
    assert!(set_title(&db, 9999, "X").await.is_err());
}

#[tokio::test]
async fn linked_emails_come_back_oldest_first_with_a_gmail_link() {
    let db = Db::open_in_memory().await.unwrap();
    let a = app(&db).await;
    sqlx::query(
        "INSERT INTO mail_account (id, provider, address) VALUES (1, 'gmail', 'me@example.com')",
    )
    .execute(db.pool())
    .await
    .unwrap();
    for (mid, subj, at, body) in [
        (
            "m1",
            "Thanks for applying",
            "2026-10-02T09:00:00Z",
            "We got it.",
        ),
        (
            "m2",
            "Interview invitation",
            "2026-10-05T09:00:00Z",
            &"word ".repeat(400),
        ),
    ] {
        sqlx::query(
            "INSERT INTO email_message (account_id, message_id, thread_id, direction, application_id, \
             from_name, from_addr, subject, body, received_at) VALUES (1, ?, 't1', 'in', ?, 'Acme HR', 'hr@acme.com', ?, ?, ?)",
        )
        .bind(mid)
        .bind(a.id)
        .bind(subj)
        .bind(body)
        .bind(at)
        .execute(db.pool())
        .await
        .unwrap();
    }
    let e = emails(&db, a.id).await.unwrap();
    assert_eq!(e.len(), 2);
    assert_eq!(e[1].subject, "Interview invitation");
    assert_eq!(e[1].from, "Acme HR <hr@acme.com>");
    assert!(e[1].excerpt.ends_with('…') && e[1].excerpt.chars().count() <= 601);
    assert!(e[1].body.len() > 1000 && e[1].direction == "in");
    assert_eq!(e[0].excerpt, "We got it.");
    assert_eq!(
        e[1].open_url.as_deref(),
        Some("https://mail.google.com/mail/?authuser=me%40example.com#all/t1")
    );
    assert!(emails(&db, a.id + 99).await.unwrap().is_empty());
}
