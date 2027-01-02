use super::*;

#[test]
fn a_one_hour_hold_with_a_reminder() {
    let f = calendar_file(7, "Analyst", Some("Acme"), "2026-12-03T17:00", None).unwrap();
    assert!(f.contains("DTSTART:20261203T170000\r\n"));
    assert!(f.contains("DTEND:20261203T180000\r\n"));
    assert!(f.contains("SUMMARY:Interview: Analyst at Acme\r\n"));
    assert!(f.contains("UID:ceevee-interview-7@ceevee.local"));
    assert!(f.contains("TRIGGER:-PT1H"));
}

#[test]
fn the_hour_rolls_over_midnight_and_the_new_year() {
    let f = calendar_file(1, "A", None, "2026-12-31T23:30", None).unwrap();
    assert!(f.contains("DTEND:20270101T003000\r\n"));
    let f = calendar_file(1, "A", None, "2028-02-28T23:30", None).unwrap();
    assert!(f.contains("DTEND:20280229T003000\r\n"));
}

#[test]
fn text_is_escaped_and_the_posting_link_is_kept() {
    let f = calendar_file(
        1,
        "Sales; East",
        Some("A, B"),
        "2026-12-03T09:00",
        Some("https://x.test/j"),
    )
    .unwrap();
    assert!(f.contains("SUMMARY:Interview: Sales\\; East at A\\, B"));
    assert!(f.contains("Posting: https://x.test/j"));
}

#[test]
fn a_time_that_is_not_a_time_gives_nothing() {
    assert_eq!(calendar_file(1, "A", None, "next week", None), None);
    assert_eq!(calendar_file(1, "A", None, "2026-13-03T09:00", None), None);
}

#[test]
fn google_gets_the_same_hour_with_no_time_zone() {
    let l = google_calendar_link("R&D Lead", Some("Acme"), "2026-12-31T23:30", None).unwrap();
    assert!(l.starts_with("https://calendar.google.com/calendar/render?action=TEMPLATE&"));
    assert!(l.contains("text=Interview%3A+R%26D+Lead+at+Acme"), "{l}");
    assert!(l.contains("dates=20261231T233000%2F20270101T003000"), "{l}");
    assert_eq!(google_calendar_link("A", None, "soon", None), None);
}
