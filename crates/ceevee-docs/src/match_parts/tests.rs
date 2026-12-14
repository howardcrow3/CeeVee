use super::*;

fn person() -> Person {
    Person {
        skills: vec!["sql".into(), "python".into(), "tableau".into()],
        profile_text: "Built dashboards in Tableau and wrote SQL and Python pipelines. \
                       Presented weekly forecasts to leadership and cleaned messy data."
            .into(),
        titles: vec!["Data Analyst".into()],
        years: Some(4.0),
    }
}

const POSTING: &str = "Responsibilities\n\
- Build dashboards in Tableau for leadership\n\
- Write SQL and Python to clean messy data\n\
- Present weekly forecasts to the business\n\
Requirements\n- 3+ years of experience\n- SQL, Python, Tableau, Spark";

#[test]
fn a_good_match_scores_every_part() {
    let b = breakdown("Senior Data Analyst", POSTING, &person());
    assert!(b.parts.iter().all(|p| p.score.is_some()), "{b:?}");
    let q = &b.parts[2];
    assert_eq!(q.score, Some(100));
    assert!(b.overall.unwrap() >= 70, "{b:?}");
}

#[test]
fn nothing_to_compare_is_not_enough_data_never_100() {
    let b = breakdown("Analyst", "We are hiring.", &Person::default());
    assert!(b.parts.iter().all(|p| p.score.is_none()), "{b:?}");
    assert_eq!(b.overall, None);
    assert!(b.parts[0].note.starts_with("Not enough data"));
}

#[test]
fn one_part_alone_gives_no_overall() {
    let p = Person {
        titles: vec!["Data Analyst".into()],
        ..Person::default()
    };
    let b = breakdown("Data Analyst", "We are hiring.", &p);
    assert_eq!(b.parts[1].score, Some(100));
    assert_eq!(b.overall, None);
}

#[test]
fn years_short_of_the_ask_scale_down() {
    let mut p = person();
    p.years = Some(2.0);
    let q = qualifications("Needs 4+ years of experience", &p);
    assert_eq!(q.score, Some(50));
    p.years = None;
    assert_eq!(qualifications("Needs 4+ years", &p).score, None);
    assert_eq!(qualifications("No number here", &p).score, None);
}

#[test]
fn the_largest_years_ask_wins() {
    assert_eq!(years_asked("2 years of SQL and 5+ years overall"), Some(5));
    assert_eq!(years_asked("Fortune 500 company"), None);
}

#[test]
fn an_unrelated_title_scores_zero_with_a_reason() {
    let t = title("Registered Nurse", &person());
    assert_eq!(t.score, Some(0));
    assert!(t.note.contains("shares a word"));
}

#[test]
fn years_come_from_dated_jobs() {
    let jobs = vec![
        (Some("2018-01".to_owned()), Some("2020-01".to_owned())),
        (Some("2022".to_owned()), None),
        (None, None),
    ];
    let y = years_from_dates(&jobs, (2026, 1)).unwrap();
    assert!((y - 6.0).abs() < 0.01, "{y}");
    assert_eq!(years_from_dates(&[(None, None)], (2026, 1)), None);
}
