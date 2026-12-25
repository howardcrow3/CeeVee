use crate::engine::{plan_fields, Action, Answers, FormField, Input};

const DECLINE: &str = "Prefer not to answer";

/// What gets picked for `label` out of `options`, given the saved answers. `None` is left to the person.
fn pick(saved: &[(&str, &str)], label: &str, options: &[&str]) -> Option<String> {
    let answers = Answers {
        saved: saved
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        ..Answers::default()
    };
    let field = FormField {
        id: "q".into(),
        label: label.into(),
        input: Input::Select(options.iter().map(|o| o.to_string()).collect()),
        required: true,
    };
    let plan = plan_fields(&[field], &answers);
    match plan.steps.into_iter().next()?.action {
        Action::Fill(v) => Some(v),
        Action::Upload(_) => None,
    }
}

#[track_caller]
fn check(saved: &[(&str, &str)], label: &str, options: &[&str], want: Option<&str>) {
    assert_eq!(pick(saved, label, options).as_deref(), want, "{label}");
}

#[test]
fn prefer_not_to_answer_finds_each_forms_own_wording() {
    for wording in [
        "I don't wish to answer",
        "I don’t wish to answer",
        "I do not want to answer",
        "Decline To Self Identify",
        "I decline to self-identify",
        "I decline to identify",
        "Prefer not to say",
        "I'd rather not say",
        "I choose not to disclose",
        "I do not wish to self-identify",
        "Decline to state",
        "Not disclosed",
    ] {
        check(
            &[("gender", DECLINE)],
            "Gender",
            &["Select", "Male", "Female", wording],
            Some(wording),
        );
    }
}

#[test]
fn prefer_not_to_answer_is_left_to_the_person_when_unclear() {
    let g = [("gender", DECLINE)];
    check(&g, "Gender", &["Male", "Female"], None);
    // Two ways to decline are two different answers.
    let two = ["Male", "Prefer not to say", "I decline to answer"];
    check(&g, "Gender", &two, None);
    // Saying no is not declining.
    check(
        &[("disability", DECLINE)],
        "Disability",
        &["I do not identify as having a disability", "Yes"],
        None,
    );
}

#[test]
fn a_real_answer_never_becomes_a_refusal() {
    let options = ["Yes", "No, I do not wish to answer"];
    check(
        &[("disability", "No, I do not have a disability")],
        "Disability",
        &options,
        None,
    );
}

#[test]
fn gender_words() {
    let mf = ["Male", "Female", "Decline to self-identify"];
    check(&[("gender", "Man")], "Gender", &mf, Some("Male"));
    check(&[("gender", "Woman")], "Gender", &mf, Some("Female"));
    check(&[("gender", "Non-binary")], "Gender", &mf, None);
    let more = ["Man", "Woman", "Nonbinary"];
    check(
        &[("gender", "Non-binary")],
        "Gender identity",
        &more,
        Some("Nonbinary"),
    );
    // Another question, though the word is inside it.
    let yn = ["Yes", "No", "Prefer not to say"];
    check(&[("gender", DECLINE)], "Are you transgender?", &yn, None);
}

#[test]
fn disability_form() {
    let options = [
        "Yes, I have a disability, or have had one in the past",
        "No, I do not have a disability and have not had one in the past",
        "I do not want to answer",
    ];
    let saved = |v| [("disability", v)];
    check(
        &saved("Yes, I have a disability"),
        "Disability Status",
        &options,
        Some(options[0]),
    );
    check(
        &saved("No, I do not have a disability"),
        "Disability Status",
        &options,
        Some(options[1]),
    );
    check(
        &saved(DECLINE),
        "Disability Status",
        &options,
        Some(options[2]),
    );
    check(
        &saved("No, I do not have a disability"),
        "Do you have a disability?",
        &["Yes", "No"],
        Some("No"),
    );
}

#[test]
fn protected_veteran_form() {
    let yes = [("veteran", "I am a protected veteran")];
    let no = [("veteran", "I am not a protected veteran")];
    let usual = [
        "I am not a protected veteran",
        "I identify as one or more of the classifications of a protected veteran",
        "I don't wish to answer",
    ];
    check(&yes, "Veteran Status", &usual, Some(usual[1]));
    check(&no, "Veteran Status", &usual, Some(usual[0]));
    check(
        &yes,
        "Are you a protected veteran?",
        &["Yes", "No"],
        Some("Yes"),
    );
    check(
        &no,
        "Are you a protected veteran?",
        &["Yes", "No"],
        Some("No"),
    );
    // Not protected does not mean never served.
    check(&no, "Are you a veteran?", &["Yes", "No"], None);
    check(
        &no,
        "Veteran status",
        &["I am a veteran", "I am not a veteran"],
        None,
    );
    let split = [
        "I am not a veteran",
        "I identify as a veteran, just not a protected veteran",
        "I identify as one or more of the classifications of protected veterans",
    ];
    check(&no, "Veteran status", &split, None);
    // About someone else.
    check(
        &yes,
        "Are you the spouse of a veteran?",
        &["Yes", "No"],
        None,
    );
}

#[test]
fn race_wording() {
    let not_hispanic = |race| [("race", race), ("hispanic", "No")];
    let forms = [
        "White/Caucasian",
        "Black/African American (Not Hispanic or Latino)",
        "Native Hawaiian or Pacific Islander",
        "American Indian or Alaskan Native",
        "Two or More Races (Not Hispanic or Latino)",
        "Asian - Not Hispanic or Latino",
        "Hispanic or Latino",
    ];
    for (race, want) in [
        ("White", 0),
        ("Black or African American", 1),
        ("Native Hawaiian or Other Pacific Islander", 2),
        ("American Indian or Alaska Native", 3),
        ("Two or more races", 4),
        ("Asian", 5),
    ] {
        check(&not_hispanic(race), "Race", &forms, Some(forms[want]));
    }
    // One list for both questions: "White" there may mean "White, not Hispanic".
    check(
        &[("race", "White"), ("hispanic", "Yes")],
        "Race",
        &forms,
        Some(forms[6]),
    );
    check(&[("race", "White")], "Race", &forms, None);
    check(
        &[("race", "White"), ("hispanic", DECLINE)],
        "Race",
        &forms,
        None,
    );
    check(
        &[("race", "Asian")],
        "Race",
        &["East Asian", "South Asian", "White"],
        None,
    );
    check(
        &[("race", "Asian")],
        "How do you embrace change?",
        &["Asian"],
        None,
    );
}

#[test]
fn hispanic_or_latino() {
    let said = |v| [("hispanic", v)];
    let pair = ["Hispanic or Latino", "Not Hispanic or Latino"];
    check(
        &said("Yes"),
        "Are you Hispanic/Latino?",
        &pair,
        Some(pair[0]),
    );
    check(
        &said("No"),
        "Are you Hispanic/Latino?",
        &pair,
        Some(pair[1]),
    );
    check(
        &said("No"),
        "Are you Hispanic/Latino?",
        &["Yes", "No"],
        Some("No"),
    );
}

#[test]
fn citizenship_and_visa() {
    let citizen = [("citizenship", "U.S. citizen")];
    check(
        &citizen,
        "Citizenship",
        &["US Citizen", "Permanent Resident"],
        Some("US Citizen"),
    );
    check(&citizen, "Citizenship", &["Non-US citizen", "Other"], None);
    check(
        &[("citizenship", "Permanent resident (green card)")],
        "Citizenship",
        &["U.S. Citizen", "Lawful Permanent Resident", "Other"],
        Some("Lawful Permanent Resident"),
    );
}

#[test]
fn yes_and_no_are_read_only_at_the_start_of_a_choice() {
    let auth = [("authorized to work", "No")];
    let label = "Are you authorized to work here?";
    check(
        &auth,
        label,
        &["Yes, with no restrictions", "I need a visa"],
        None,
    );
    check(
        &auth,
        label,
        &["Yes", "No, I need a visa"],
        Some("No, I need a visa"),
    );
}

#[test]
fn authorized_without_sponsorship_needs_both_answers() {
    let label = "Are you authorized to work in the US without sponsorship?";
    let yn = ["Yes", "No"];
    let both = |s| [("authorized to work", "Yes"), ("sponsorship", s)];
    check(&both("No"), label, &yn, Some("Yes"));
    check(&both("Yes"), label, &yn, None);
    check(&both("Yes")[..1], label, &yn, None);
    check(
        &both("No")[1..],
        "Can you work without visa sponsorship?",
        &yn,
        None,
    );
}
