use super::*;
use crate::agree::{ACCEPT, PRIVACY};

#[derive(Default)]
struct Scripted {
    url: String,
    text: String,
    fields: Vec<FormField>,
    filled: Vec<(String, String)>,
    uploaded: Vec<(String, String)>,
    visited: Vec<String>,
    /// A form in a frame: its address and fields.
    frame: Option<(String, Vec<FormField>)>,
    /// A field the page will not take an answer for.
    stubborn: String,
}

impl BrowserDriver for Scripted {
    async fn goto(&mut self, url: &str) -> Result<()> {
        self.visited.push(url.to_string());
        if let Some((_, fields)) = self.frame.take_if(|(u, _)| u == url) {
            self.url = url.to_string();
            self.fields = fields;
        }
        if self.url.is_empty() {
            self.url = url.to_string();
        }
        Ok(())
    }
    async fn current_url(&mut self) -> Result<String> {
        Ok(self.url.clone())
    }
    async fn page_text(&mut self) -> Result<String> {
        Ok(self.text.clone())
    }
    async fn fields(&mut self) -> Result<Vec<FormField>> {
        Ok(self.fields.clone())
    }
    async fn embedded_form(&mut self) -> Result<Option<String>> {
        Ok(self.frame.as_ref().map(|(u, _)| u.clone()))
    }
    async fn fill(&mut self, id: &str, value: &str) -> Result<bool> {
        self.filled.push((id.into(), value.into()));
        Ok(id != self.stubborn)
    }
    async fn upload(&mut self, id: &str, path: &str) -> Result<()> {
        self.uploaded.push((id.into(), path.into()));
        Ok(())
    }
}

fn field(id: &str, label: &str, input: Input, required: bool) -> FormField {
    FormField {
        id: id.into(),
        label: label.into(),
        input,
        required,
    }
}

fn answers() -> Answers {
    let mut a = Answers {
        first_name: "Ada".into(),
        last_name: "Lovelace".into(),
        email: "ada@example.com".into(),
        phone: "555-0100".into(),
        resume_pdf: Some("/tmp/resume.pdf".into()),
        ..Answers::default()
    };
    a.saved.insert("authorized to work".into(), "Yes".into());
    a
}

const URL: &str = "https://boards.greenhouse.io/acme/jobs/1";

#[tokio::test]
async fn fills_known_fields_and_uploads_the_resume() {
    let mut d = Scripted {
        fields: vec![
            field("f", "First Name *", Input::Text, true),
            field("l", "Last Name", Input::Text, true),
            field("e", "Email", Input::Text, true),
            field("r", "Resume/CV", Input::File, true),
        ],
        ..Scripted::default()
    };
    let r = fill_application(&mut d, URL, &answers()).await.unwrap();
    assert_eq!(r.ats, Ats::Greenhouse);
    assert_eq!(r.filled.len(), 4);
    assert_eq!(d.filled[0], ("f".into(), "Ada".into()));
    assert_eq!(
        d.uploaded,
        vec![("r".to_string(), "/tmp/resume.pdf".to_string())]
    );
    assert!(r.missing_required().is_empty());
}

#[tokio::test]
async fn sensitive_questions_use_only_saved_answers() {
    let mut d = Scripted {
        fields: vec![
            field(
                "a",
                "Are you legally authorized to work in the US?",
                Input::Text,
                true,
            ),
            field("s", "Will you require visa sponsorship?", Input::Text, true),
            field("g", "Gender identity", Input::Text, false),
            field("pay", "Desired salary", Input::Text, false),
        ],
        ..Scripted::default()
    };
    let r = fill_application(&mut d, URL, &answers()).await.unwrap();
    assert_eq!(r.filled.len(), 1);
    assert!(r.filled[0].review, "sensitive answers are always reviewed");
    assert_eq!(r.skipped.len(), 3);
    assert_eq!(
        r.missing_required(),
        vec!["Will you require visa sponsorship?"]
    );
    assert_eq!(d.filled.len(), 1);
}

#[tokio::test]
async fn unknown_fields_are_left_alone_and_a_missing_document_is_reported() {
    let mut a = answers();
    a.resume_pdf = None;
    let mut d = Scripted {
        fields: vec![
            field("c", "Favourite colour", Input::Text, false),
            field("r", "Resume", Input::File, true),
            field("cl", "Cover letter", Input::File, false),
        ],
        ..Scripted::default()
    };
    let r = fill_application(&mut d, URL, &a).await.unwrap();
    assert!(r.filled.is_empty());
    assert!(d.filled.is_empty() && d.uploaded.is_empty());
    assert_eq!(r.missing_required(), vec!["Resume"]);
}

#[tokio::test]
async fn dropdowns_only_take_a_listed_choice() {
    let mut d = Scripted {
        fields: vec![
            field(
                "w",
                "Are you authorized to work in the United States?",
                Input::Select(vec!["Select".into(), "Yes, I am".into(), "No".into()]),
                true,
            ),
            field(
                "v",
                "Do you require visa sponsorship?",
                Input::Select(vec!["Maybe".into()]),
                true,
            ),
        ],
        ..Scripted::default()
    };
    let mut a = answers();
    a.saved.insert("sponsorship".into(), "No".into());
    let r = fill_application(&mut d, URL, &a).await.unwrap();
    assert_eq!(d.filled, vec![("w".to_string(), "Yes, I am".to_string())]);
    assert_eq!(r.skipped.len(), 1);
}

#[tokio::test]
async fn refuses_the_never_list_before_touching_the_browser() {
    let mut d = Scripted::default();
    let e = fill_application(
        &mut d,
        "https://www.linkedin.com/jobs/view/1/apply/",
        &answers(),
    )
    .await
    .unwrap_err();
    assert!(e.to_string().contains("LinkedIn Easy Apply"));
    assert!(d.visited.is_empty());
}

#[tokio::test]
async fn refuses_a_page_that_turns_out_to_be_a_captcha() {
    let mut d = Scripted {
        text: "Please complete the CAPTCHA to continue".into(),
        fields: vec![field("e", "Email", Input::Text, true)],
        ..Scripted::default()
    };
    let e = fill_application(&mut d, URL, &answers()).await.unwrap_err();
    assert!(e.to_string().contains("CAPTCHA"));
    assert!(d.filled.is_empty());
}

#[tokio::test]
async fn refuses_a_redirect_onto_a_blocked_page() {
    let mut d = Scripted {
        url: "https://www.linkedin.com/messaging/thread/1".into(),
        ..Scripted::default()
    };
    assert!(fill_application(&mut d, URL, &answers()).await.is_err());
}

#[test]
fn answers_from_a_profile() {
    let a = Answers::from_parts(
        "Ada King Lovelace",
        Some(" ada@example.com "),
        None,
        Some("London, UK"),
        &[
            "https://www.linkedin.com/in/ada".to_string(),
            "https://ada.example".to_string(),
        ],
        &[("Authorized To Work".to_string(), "Yes".to_string())],
    );
    assert_eq!(
        (a.first_name.as_str(), a.last_name.as_str()),
        ("Ada", "King Lovelace")
    );
    assert_eq!(a.email, "ada@example.com");
    assert_eq!(a.city, "London");
    assert!(a.linkedin.contains("linkedin.com/in/ada"));
    assert_eq!(a.website, "https://ada.example");
    assert_eq!(
        a.saved_for("Are you authorized to work in the US?"),
        Some("Yes")
    );
}

#[test]
fn a_single_name_is_a_first_name_only() {
    let a = Answers::from_parts("Cher", None, None, None, &[], &[]);
    assert_eq!((a.first_name.as_str(), a.last_name.as_str()), ("Cher", ""));
}

#[test]
fn a_plan_needs_no_browser_and_leaves_sensitive_and_unknown_fields_alone() {
    let fields = vec![
        field("e", "Email", Input::Text, true),
        field("r", "Resume/CV", Input::File, true),
        field(
            "w",
            "Are you authorized to work in the US?",
            Input::Text,
            true,
        ),
        field("s", "Will you require sponsorship?", Input::Text, true),
        field("q", "Favourite colour", Input::Text, false),
    ];
    let p = plan_fields(&fields, &answers());
    assert_eq!(
        p.steps,
        vec![
            Step {
                field_id: "e".into(),
                action: Action::Fill("ada@example.com".into())
            },
            Step {
                field_id: "r".into(),
                action: Action::Upload("/tmp/resume.pdf".into())
            },
            Step {
                field_id: "w".into(),
                action: Action::Fill("Yes".into())
            },
        ]
    );
    // The saved answer is shown for review; the unanswered ones are left for the person.
    assert!(p
        .filled
        .iter()
        .any(|f| f.label.contains("authorized") && f.review));
    assert_eq!(
        p.skipped
            .iter()
            .map(|s| s.label.as_str())
            .collect::<Vec<_>>(),
        vec!["Will you require sponsorship?", "Favourite colour"]
    );
}

#[test]
fn a_choice_is_picked_only_when_one_clearly_fits() {
    let pick = |options: &[&str], value: &str| {
        let o: Vec<String> = options.iter().map(|s| s.to_string()).collect();
        crate::choice::pick(&o, value)
    };
    assert_eq!(pick(&["Female", "Male"], "male").as_deref(), Some("Male"));
    assert_eq!(
        pick(&["Female (she)", "Male (he)"], "Male").as_deref(),
        Some("Male (he)")
    );
    assert_eq!(pick(&["Woman", "Other"], "Man"), None);
    assert_eq!(
        pick(&["Yes, I am", "No, I am not"], "Yes").as_deref(),
        Some("Yes, I am")
    );
    assert_eq!(pick(&["I know someone here", "Not sure"], "No"), None);
    assert_eq!(
        pick(&["Yes, a citizen", "Yes, on a visa", "No"], "Yes"),
        None
    );
}

#[tokio::test]
async fn an_answer_the_page_did_not_take_is_handed_back_and_blocks_submitting() {
    let yes_no = || Input::Select(vec!["Yes".into(), "No".into()]);
    let mut d = Scripted {
        fields: vec![
            field("q", "Are you authorized to work here?", yes_no(), false),
            field("e", "Email", Input::Text, true),
        ],
        stubborn: "q".into(),
        ..Scripted::default()
    };
    let r = fill_application(&mut d, URL, &answers()).await.unwrap();
    assert_eq!(r.filled.len(), 1, "the rest of the form is still filled");
    assert_eq!(r.filled[0].label, "Email");
    assert_eq!(r.missing_required(), ["Are you authorized to work here?"]);
    assert!(!r.checklist().ready_to_submit);
}

#[tokio::test]
async fn follows_a_known_form_shown_inside_a_company_site() {
    let form = "https://job-boards.greenhouse.io/embed/job_app?for=acme&token=1";
    let site = |frame: &str| Scripted {
        fields: vec![field("q", "Search jobs", Input::Text, false)],
        frame: Some((
            frame.to_string(),
            vec![field("f", "First Name", Input::Text, true)],
        )),
        ..Scripted::default()
    };
    let mut d = site(form);
    let r = fill_application(&mut d, "https://acme.com/careers/1", &answers())
        .await
        .unwrap();
    assert_eq!(r.ats, Ats::Greenhouse);
    assert_eq!(r.url, form);
    assert_eq!(d.filled, [("f".to_string(), "Ada".to_string())]);

    // A frame from anywhere else is not followed.
    let mut d = site("https://ads.example.com/form");
    let r = fill_application(&mut d, "https://acme.com/careers/1", &answers())
        .await
        .unwrap();
    assert_eq!(d.visited, ["https://acme.com/careers/1"]);
    assert!(d.filled.is_empty() && !r.checklist().ready_to_submit);
}

#[tokio::test]
async fn opens_the_form_page_of_a_lever_job_and_a_page_without_a_form_is_never_ready() {
    let mut d = Scripted::default();
    let r = fill_application(&mut d, "https://jobs.lever.co/acme/0a-1b", &answers())
        .await
        .unwrap();
    assert_eq!(d.visited, ["https://jobs.lever.co/acme/0a-1b/apply"]);
    assert!(!r.checklist().ready_to_submit);
}

/// What goes into one field, given the answers. `None` is left to the person.
fn one(a: &Answers, label: &str, input: Input) -> Option<String> {
    let plan = plan_fields(&[field("q", label, input, true)], a);
    match plan.steps.into_iter().next()?.action {
        Action::Fill(v) => Some(v),
        Action::Upload(_) => None,
    }
}

fn list(options: &[&str]) -> Input {
    Input::Select(options.iter().map(|o| o.to_string()).collect())
}

fn everyday() -> Answers {
    let mut a = Answers::from_parts("Ada Lovelace", None, None, Some("Boston, MA"), &[], &[]);
    a.employers = vec!["Globex Corp.".into()];
    a.applying_to = "Acme, Inc.".into();
    for (k, v) in [
        (HEAR_ABOUT, "Company website"),
        (RELOCATE, "No"),
        (WORKED_BEFORE, FROM_HISTORY),
        ("authorized to work", "Yes"),
        ("eligible to work", "Yes"),
        ("sponsorship", "Yes"),
    ] {
        a.saved.insert(k.into(), v.into());
    }
    a
}

#[test]
fn places_are_written_the_way_each_form_wants() {
    let a = everyday();
    let full = "Boston, Massachusetts, United States";
    let get = |label, input| one(&a, label, input);
    assert_eq!(get("Location (City)", Input::Search).as_deref(), Some(full));
    assert_eq!(get("City", Input::Text).as_deref(), Some("Boston"));
    assert_eq!(get("State", list(&["MA", "MD"])).as_deref(), Some("MA"));
    let codes = list(&["United Kingdom+44", "United States+1"]);
    assert_eq!(get("Country", codes).as_deref(), Some("United States+1"));
    let abroad = Answers::from_parts("Ada", None, None, Some("London, UK"), &[], &[]);
    assert_eq!(one(&abroad, "Location (City)", Input::Search), None);
    assert_eq!(one(&abroad, "Country", list(&["United States"])), None);
}

#[test]
fn where_the_job_was_heard_of_finds_the_forms_wording() {
    let a = everyday();
    let q = "How did you hear about us?";
    let get = |o: &[&str]| one(&a, q, list(o));
    assert_eq!(
        get(&["LinkedIn", "Acme's Careers Page", "Other"]).as_deref(),
        Some("Acme's Careers Page")
    );
    assert_eq!(get(&["LinkedIn", "Other"]).as_deref(), Some("Other"));
    assert_eq!(get(&["LinkedIn", "Glassdoor"]), None);
}

#[test]
fn past_employment_comes_from_the_work_history_and_only_when_allowed() {
    let mut a = everyday();
    let yes_no = || list(&["Yes", "No"]);
    let q = "Have you ever been employed by Acme?";
    assert_eq!(one(&a, q, yes_no()).as_deref(), Some("No"));
    a.applying_to = "Globex".into();
    let globex = "Have you previously worked at Globex?";
    assert_eq!(one(&a, globex, yes_no()).as_deref(), Some("Yes"));
    // It is not about the company this goes to.
    assert_eq!(one(&a, q, yes_no()), None);
    a.employers.clear();
    assert_eq!(
        one(&a, globex, yes_no()),
        None,
        "no work history to look at"
    );
    let mut a = everyday();
    a.saved.remove(WORKED_BEFORE);
    assert_eq!(one(&a, q, yes_no()), None, "not allowed");
}

#[test]
fn a_right_to_work_that_needs_a_sponsor_is_not_called_permanent() {
    let mut a = everyday();
    let yes_no = || list(&["Yes", "No"]);
    let any = "Are you eligible to work in the US for any employer?";
    assert_eq!(one(&a, any, yes_no()), None);
    a.saved.insert("sponsorship".into(), "No".into());
    assert_eq!(one(&a, any, yes_no()).as_deref(), Some("Yes"));
}

#[test]
fn work_questions_get_the_answer_to_what_they_ask() {
    let mut a = everyday();
    a.saved.insert("sponsorship".into(), "No".into());
    a.saved.insert("authorization to work".into(), "Yes".into());
    let get = |q| one(&a, q, list(&["Yes", "No"]));
    for q in [
        "Will you require sponsorship to maintain authorization to work in the United States?",
        "Do you need sponsorship in order to be authorized to work here?",
    ] {
        assert_eq!(get(q).as_deref(), Some("No"), "{q}");
    }
    let us = "Are you legally authorized to work in the United States?";
    assert_eq!(get(us).as_deref(), Some("Yes"));
    for q in [
        "Are you legally authorized to work in Mexico?",
        "If you are not authorized to work here, what sponsorship would you need?",
    ] {
        assert_eq!(get(q), None, "{q}");
    }
    a.saved.insert("sponsorship".into(), "Yes".into());
    let both = "Do you need sponsorship in order to be authorized to work here?";
    let yes = one(&a, both, list(&["Yes", "No"]));
    assert_eq!(yes.as_deref(), Some("Yes"));
}

#[test]
fn a_question_that_says_confirm_is_still_a_question() {
    let a = everyday();
    let q = "Please confirm you are legally authorized to work in the United States.";
    assert_eq!(one(&a, q, list(&["Yes", "No"])).as_deref(), Some("Yes"));
    // One choice is not a question: there is nothing to answer, only to accept.
    assert_eq!(one(&a, q, list(&["Yes"])), None);
}

#[test]
fn a_box_named_after_a_site_is_not_reported_as_filled() {
    let mut a = everyday();
    a.linkedin = "https://linkedin.com/in/ada".into();
    let plan = plan_fields(&[field("q", "LinkedIn", Input::Checkbox, true)], &a);
    assert!(plan.steps.is_empty() && plan.filled.is_empty());
    assert_eq!(plan.skipped.len(), 1);
}

#[test]
fn an_accepted_statement_is_listed_to_check() {
    let mut a = everyday();
    a.saved.insert(PRIVACY.into(), ACCEPT.into());
    let q = "I have read and accept the Privacy Notice";
    let plan = plan_fields(&[field("q", q, Input::Checkbox, true)], &a);
    assert_eq!(plan.steps[0].action, Action::Fill("yes".into()));
    assert!(plan.filled[0].review);
}

fn batch_form() -> Vec<FormField> {
    vec![
        field("n", "Full name", Input::Text, true),
        field(
            "s",
            "Will you need sponsorship?",
            list(&["Yes", "No"]),
            true,
        ),
        field("w", "Why Acme?", Input::Textarea, true),
        field("a", "Agreement to Arbitrate", list(&["I agree"]), true),
        field("x", "If yes, explain", Input::Text, false),
        field("x2", "If yes, explain", Input::Text, false),
        field("cv", "Resume", Input::File, true),
    ]
}

#[test]
fn the_person_is_shown_everything_but_their_contact_details() {
    let mut a = everyday();
    let asked = questions(&batch_form(), &a);
    let short: Vec<_> = asked
        .iter()
        .map(|q| (q.label.as_str(), q.answer.as_deref(), q.agreement, q.long))
        .collect();
    assert_eq!(
        short,
        [
            ("Will you need sponsorship?", Some("Yes"), false, false),
            ("Why Acme?", None, false, true),
            ("Agreement to Arbitrate", None, true, false),
            ("If yes, explain", None, false, false),
            ("If yes, explain", None, false, false),
            ("Resume", None, false, false),
        ]
    );
    a.resume_pdf = Some("cv.pdf".into());
    assert!(questions(&batch_form(), &a)
        .iter()
        .all(|q| q.label != "Resume"));
}

#[test]
fn only_approved_answers_go_into_a_form_sent_for_the_person() {
    let mut a = everyday();
    a.resume_pdf = Some("cv.pdf".into());
    let ok = |q: &str, v: &str| (q.to_string(), v.to_string());
    a.approved = Some(vec![
        ok("Why Acme?", "I like maps."),
        ok("Agreement to Arbitrate", "I agree"),
        ok("If yes, explain", ""),
        ok("If yes, explain", "Second"),
    ]);
    let plan = plan_fields(&batch_form(), &a);
    let done: Vec<_> = plan
        .steps
        .iter()
        .map(|s| (s.field_id.as_str(), s.action.clone()))
        .collect();
    let fill = |v: &str| Action::Fill(v.into());
    assert_eq!(
        done,
        [
            ("n", fill("Ada Lovelace")),
            ("w", fill("I like maps.")),
            ("a", fill("I agree")),
            ("x2", fill("Second")),
            ("cv", Action::Upload("cv.pdf".into())),
        ]
    );
    // A saved answer the person did not see for this form stays out, and holds the form back.
    let held = plan.skipped.iter().find(|s| s.required).unwrap();
    assert_eq!(held.label, "Will you need sponsorship?");
    a.approved = Some(vec![ok("Will you need sponsorship?", "Maybe")]);
    let plan = plan_fields(&batch_form()[1..2], &a);
    assert!(plan.steps.is_empty());
    assert!(plan.skipped[0].reason.contains("choices changed"));
}

#[test]
fn tick_boxes_with_several_answers_are_left_to_the_person_and_sent_as_approved() {
    let several = |label: &str, o: &[&str]| FormField {
        id: label.into(),
        label: label.into(),
        input: Input::Several(o.iter().map(|s| s.to_string()).collect()),
        required: true,
    };
    let form = [
        several(
            "In what cities are you available to work?",
            &["Boston", "Denver"],
        ),
        several("How did you hear about us?", &["Newspaper", "LinkedIn"]),
    ];
    let mut a = everyday();
    a.city = "Boston".into();
    a.saved.insert(HEAR_ABOUT.into(), "LinkedIn".into());
    let asked = questions(&form, &a);
    // The person's own city is not an answer to where they could work.
    assert_eq!(asked[0].answer, None);
    assert_eq!(asked[1].answer.as_deref(), Some("LinkedIn"));
    assert!(asked.iter().all(|q| q.several && q.options.len() == 2));

    let approve = |v: &str| Some(vec![(form[0].label.clone(), v.to_string())]);
    a.approved = approve("Boston\nDenver");
    let plan = plan_fields(&form[..1], &a);
    assert_eq!(plan.steps[0].action, Action::Fill("Boston\nDenver".into()));
    assert_eq!(plan.filled[0].value, "Boston, Denver");
    a.approved = approve("Boston\nParis");
    assert!(plan_fields(&form[..1], &a).steps.is_empty());
}
