//! The auto-fill engine. It drives a [`BrowserDriver`] through an application form: opens the
//! page (after the never-list check), reads the fields, fills the ones it can answer from the
//! person's profile and saved answers, and stops. It never clicks a submit control; submitting is
//! a separate, policy-gated step.
//!
//! The driver is a trait so the engine is tested against a scripted page, and the real browser
//! (Chrome or Edge over CDP) plugs in behind it.

use std::collections::BTreeMap;

use ceevee_core::{Error, Result};

use crate::agree::{agreement, Agreement};
use crate::ats::{detect, form_url, Ats};
use crate::choice::{pick, pick_saved, pick_source};
use crate::fields::{classify_field, FieldKind};
use crate::guard::check_navigation;
use crate::places::{short_state, us_place, US};

/// What kind of control a field is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Input {
    Text,
    /// A text box that lists matches as you type; one of them has to be picked.
    Search,
    Textarea,
    Select(Vec<String>),
    /// Tick boxes for one question, where more than one can be right. Its answer is one choice a line.
    Several(Vec<String>),
    Checkbox,
    File,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormField {
    /// A handle the driver understands (a selector or an element id).
    pub id: String,
    pub label: String,
    pub input: Input,
    pub required: bool,
}

/// The slice of a browser the engine needs.
#[allow(async_fn_in_trait)]
pub trait BrowserDriver {
    async fn goto(&mut self, url: &str) -> Result<()>;
    async fn current_url(&mut self) -> Result<String>;
    /// Visible text of the page, used to spot CAPTCHA and sign-up pages.
    async fn page_text(&mut self) -> Result<String>;
    async fn fields(&mut self) -> Result<Vec<FormField>>;
    /// Put a value in a field. `false` when the page did not take it.
    async fn fill(&mut self, field_id: &str, value: &str) -> Result<bool>;
    async fn upload(&mut self, field_id: &str, path: &str) -> Result<()>;
    /// The address of a job system's form shown inside this page, as company career sites do.
    async fn embedded_form(&mut self) -> Result<Option<String>> {
        Ok(None)
    }
    /// Press the final submit button, if the page has one, and wait for the page to settle. `false`
    /// when there is none. Drivers that cannot submit leave this as it is.
    async fn click_submit(&mut self) -> Result<bool> {
        Err(Error::Invalid("this browser cannot submit".into()))
    }
}

/// Places outside the United States that job forms ask about by name.
const ELSEWHERE: &[&str] = &[
    "canada",
    "mexico",
    "united kingdom",
    "the uk",
    "ireland",
    "europe",
    "the eu",
    "germany",
    "france",
    "spain",
    "portugal",
    "italy",
    "netherlands",
    "poland",
    "sweden",
    "switzerland",
    "israel",
    "india",
    "japan",
    "china",
    "singapore",
    "korea",
    "philippines",
    "australia",
    "new zealand",
    "brazil",
    "argentina",
    "colombia",
];

/// The saved answers below are found by what the question is, not by a phrase in it.
pub const ADULT: &str = "adult";
pub const RELOCATE: &str = "relocate";
pub const ONSITE: &str = "onsite";
pub const HEAR_ABOUT: &str = "hear_about";
pub const WORKED_BEFORE: &str = "worked_before";
/// The [`WORKED_BEFORE`] answer that lets CeeVee look at the work history.
pub const FROM_HISTORY: &str = "Answer from my work history";

/// Everything the engine may put into a form. Sensitive questions are answered only from `saved`.
#[derive(Debug, Clone, Default)]
pub struct Answers {
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub phone: String,
    pub city: String,
    /// The full name of the state, when the person's place is in the United States.
    pub state: String,
    pub country: String,
    pub current_company: String,
    pub current_title: String,
    /// Everyone the person has worked for, from their work history.
    pub employers: Vec<String>,
    /// The company this application goes to, when known.
    pub applying_to: String,
    pub linkedin: String,
    pub website: String,
    pub resume_pdf: Option<String>,
    pub cover_letter_pdf: Option<String>,
    /// Answers the person saved on purpose, keyed by a lower-case phrase from the question, for
    /// example "authorized to work" or "sponsorship" or "salary".
    pub saved: BTreeMap<String, String>,
    /// What the person read and approved for this one form, in the form's order: the question and
    /// its answer. When set, nothing but this, their contact details and their documents goes in.
    pub approved: Option<Vec<(String, String)>>,
}

impl Answers {
    /// Build the answers from a saved profile. `links` are the profile's web addresses; the
    /// LinkedIn one and the first other one are picked by their address. `facts` are the saved
    /// question answers; only the ones the person saved are ever used for sensitive questions.
    pub fn from_parts(
        full_name: &str,
        email: Option<&str>,
        phone: Option<&str>,
        location: Option<&str>,
        links: &[String],
        facts: &[(String, String)],
    ) -> Self {
        let full_name = full_name.trim();
        let (first, last) = match full_name.split_once(char::is_whitespace) {
            Some((f, l)) => (f.trim(), l.trim()),
            None => (full_name, ""),
        };
        let linkedin = links.iter().find(|l| l.contains("linkedin.com"));
        let website = links.iter().find(|l| !l.contains("linkedin.com"));
        // "Boston, MA" fills a city field with "Boston".
        let city = location
            .map(|l| l.split(',').next().unwrap_or(l).trim())
            .unwrap_or("");
        let us = us_place(location.unwrap_or(""));
        Self {
            state: us.map(|p| p.state.to_string()).unwrap_or_default(),
            country: us.map(|_| US.to_string()).unwrap_or_default(),
            first_name: first.to_string(),
            last_name: last.to_string(),
            email: email.unwrap_or("").trim().to_string(),
            phone: phone.unwrap_or("").trim().to_string(),
            city: city.to_string(),
            linkedin: linkedin.cloned().unwrap_or_default(),
            website: website.cloned().unwrap_or_default(),
            resume_pdf: None,
            cover_letter_pdf: None,
            current_company: String::new(),
            current_title: String::new(),
            employers: Vec::new(),
            applying_to: String::new(),
            approved: None,
            saved: facts
                .iter()
                .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.clone()))
                .collect(),
        }
    }

    fn full_name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
            .trim()
            .to_string()
    }

    /// "Boston, Massachusetts, United States", as lists of cities write it.
    fn place(&self) -> Option<String> {
        (!self.city.is_empty() && !self.state.is_empty())
            .then(|| format!("{}, {}, {}", self.city, self.state, self.country))
    }

    /// Whether the person worked for the company before, from their work history. Only when they
    /// said it may be used for this, and only for a question that names the company.
    fn worked_here(&self, label: &str) -> Option<String> {
        if self.saved.get(WORKED_BEFORE)? != FROM_HISTORY {
            return None;
        }
        let words = |s: &str| -> String {
            let w: Vec<String> = s
                .to_lowercase()
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| !w.is_empty() && !["inc", "llc", "ltd", "corp", "co"].contains(w))
                .map(str::to_string)
                .collect();
            format!(" {} ", w.join(" "))
        };
        let company = words(&self.applying_to);
        if company.trim().is_empty()
            || self.employers.is_empty()
            || !words(label).contains(&company)
        {
            return None;
        }
        let same = |e: &String| {
            let e = words(e);
            e.contains(&company) || (!e.trim().is_empty() && company.contains(&e))
        };
        Some(
            if self.employers.iter().any(same) {
                "Yes"
            } else {
                "No"
            }
            .to_string(),
        )
    }

    /// A saved answer whose key appears in the question.
    pub fn saved_for(&self, label: &str) -> Option<&str> {
        self.saved_entry(label).map(|(_, v)| v)
    }

    /// The same, with the key it was saved under.
    fn saved_entry(&self, label: &str) -> Option<(&str, &str)> {
        let l = label.to_lowercase();
        // About someone else.
        if l.contains("spouse") {
            return None;
        }
        // From the start of a word: "embrace" does not ask about race.
        let asks = |key: &str| {
            !key.is_empty()
                && l.match_indices(key)
                    .any(|(i, _)| !l[..i].ends_with(char::is_alphanumeric))
        };
        // "Authorized to work without sponsorship" is two questions in one: yes only when both say so.
        // "If you are not authorized, what sponsorship would you need?" depends on another answer.
        if l.trim_start().starts_with("if ") {
            return None;
        }
        // The same goes for the right to work there for good, or for anyone.
        let unlimited = ["permanent", "unrestricted", "any employer", "indefinite"]
            .iter()
            .any(|w| l.contains(w))
            && (l.contains("work") || l.contains("authoriz"));
        if unlimited || (l.contains("without") && l.contains("sponsor")) {
            let find = |part: &str| self.saved.iter().find(|(k, _)| k.contains(part));
            let (key, authorized) = find("to work")?;
            let (_, sponsor) = find("sponsor")?;
            let plain = authorized.trim().eq_ignore_ascii_case("yes")
                && sponsor.trim().eq_ignore_ascii_case("no");
            return plain.then_some((key.as_str(), authorized.as_str()));
        }
        // "Will you need sponsorship to keep your authorization to work?" is about the sponsor.
        let sponsor = l.contains("sponsor");
        // The saved answers are about the United States.
        let abroad = ELSEWHERE.iter().any(|c| asks(c));
        let about_work = |k: &str| k.contains("work") || k.contains("sponsor");
        self.saved
            .iter()
            .filter(|(k, _)| !sponsor || k.contains("sponsor"))
            .filter(|(k, _)| !abroad || !about_work(k))
            .find(|(k, _)| asks(k))
            .map(|(k, v)| (k.as_str(), v.as_str()))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filled {
    pub label: String,
    pub value: String,
    pub kind: FieldKind,
    /// Sensitive and salary answers are always shown to the person in the review list.
    pub review: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skipped {
    pub label: String,
    pub required: bool,
    pub reason: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FillReport {
    pub ats: Ats,
    pub url: String,
    pub filled: Vec<Filled>,
    pub skipped: Vec<Skipped>,
}

impl FillReport {
    /// Required fields the engine could not answer: the person has to do these.
    pub fn missing_required(&self) -> Vec<&str> {
        self.skipped
            .iter()
            .filter(|s| s.required)
            .map(|s| s.label.as_str())
            .collect()
    }
}

fn refused(r: crate::guard::Refusal) -> Error {
    Error::Invalid(r.reason().to_string())
}

/// Whether these fields are an application form, not a search box or a newsletter sign-up.
pub fn is_application(fields: &[FormField]) -> bool {
    fields.iter().any(|f| {
        f.input == Input::File
            || matches!(
                classify_field(&f.label),
                FieldKind::FirstName | FieldKind::FullName | FieldKind::ResumeUpload
            )
    })
}

/// Go to a page, unless it or the page it leads to is one automation must not touch.
async fn open<D: BrowserDriver>(driver: &mut D, url: &str) -> Result<String> {
    check_navigation(url, None).map_err(refused)?;
    driver.goto(url).await?;
    let landed = driver.current_url().await?;
    let text = driver.page_text().await?;
    check_navigation(&landed, Some(&text)).map_err(refused)?;
    Ok(landed)
}

/// Open the form for a posting and read what it asks, without putting anything in it. Returns the
/// address it was found at.
pub async fn read_form<D: BrowserDriver>(
    driver: &mut D,
    url: &str,
) -> Result<(String, Vec<FormField>)> {
    let mut landed = open(driver, &form_url(url)).await?;
    let mut fields = driver.fields().await?;
    if !is_application(&fields) {
        // Only a job system CeeVee knows is followed; any other frame is not the company's form.
        let inside = driver.embedded_form().await?;
        if let Some(form) = inside.filter(|u| detect(u) != Ats::Unknown) {
            landed = open(driver, &form).await?;
            fields = driver.fields().await?;
        }
    }
    Ok((landed, fields))
}

/// One question for the person to read before a form is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub label: String,
    pub required: bool,
    pub options: Vec<String>,
    /// More than one of the options can be picked; the answer has one a line.
    pub several: bool,
    /// It asks them to agree to something.
    pub agreement: bool,
    /// Room for a written answer, not just a word or a date.
    pub long: bool,
    /// The person's own saved answer, when there is one.
    pub answer: Option<String>,
}

/// Contact details and documents. These are the same on every form, so they are not asked about.
fn plain(field: &FormField) -> bool {
    use FieldKind::*;
    field.input == Input::File
        || matches!(
            classify_field(&field.label),
            FirstName
                | LastName
                | FullName
                | PreferredName
                | Email
                | Phone
                | City
                | State
                | Country
                | LinkedIn
                | Website
        ) && !matches!(field.input, Input::Checkbox | Input::Several(_))
}

/// What the person should read before this form is sent, in the form's order: every question that is
/// not plainly their contact details, and those too when one is required and has no answer.
pub fn questions(fields: &[FormField], answers: &Answers) -> Vec<Asked> {
    fields
        .iter()
        .filter_map(|f| {
            let one = plan_fields(std::slice::from_ref(f), answers);
            let answer = one.steps.into_iter().next().map(|s| match s.action {
                Action::Fill(v) | Action::Upload(v) => v,
            });
            if plain(f) && (answer.is_some() || !f.required) {
                return None;
            }
            Some(Asked {
                label: f.label.clone(),
                required: f.required,
                options: match &f.input {
                    Input::Select(o) | Input::Several(o) => {
                        o.iter().filter(|o| !o.is_empty()).cloned().collect()
                    }
                    Input::Checkbox => vec!["yes".into()],
                    _ => Vec::new(),
                },
                several: matches!(f.input, Input::Several(_)),
                agreement: agreement(&f.label, &f.input, answers).is_some(),
                long: f.input == Input::Textarea,
                answer,
            })
        })
        .collect()
}

/// Open the posting and fill what can be answered. Stops before any submit control.
pub async fn fill_application<D: BrowserDriver>(
    driver: &mut D,
    url: &str,
    answers: &Answers,
) -> Result<FillReport> {
    let (landed, fields) = read_form(driver, url).await?;
    let mut report = FillReport {
        ats: detect(&landed),
        url: landed,
        filled: Vec::new(),
        skipped: Vec::new(),
    };
    let plan = plan_fields(&fields, answers);
    report.skipped = plan.skipped;
    // Each step has its own line in `filled`, in the same order.
    for (step, line) in plan.steps.iter().zip(plan.filled) {
        let took = match &step.action {
            Action::Fill(value) => driver.fill(&step.field_id, value).await?,
            Action::Upload(path) => {
                driver.upload(&step.field_id, path).await?;
                true
            }
        };
        if took {
            report.filled.push(line);
        } else {
            // Required whatever the form says: it may hold half an answer, so a person looks first.
            report.skipped.push(Skipped {
                label: line.label,
                required: true,
                reason: "the page did not accept it, please fill this one in".into(),
            });
        }
    }
    if report.filled.is_empty() && report.skipped.iter().all(|s| !s.required) {
        // Nothing was filled in, so this is not a finished form and must not be sent.
        report.skipped.push(Skipped {
            label: "Application form".into(),
            required: true,
            reason: "CeeVee could not find the form on this page".into(),
        });
    }
    Ok(report)
}

/// One thing to do to a form: put a value in a field, or attach a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Action {
    Fill(String),
    /// A path to the document on this computer.
    Upload(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub field_id: String,
    pub action: Action,
}

/// What to do with a form, decided without touching a browser. The same decisions serve the
/// built-in browser and the companion extension.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Plan {
    pub steps: Vec<Step>,
    pub filled: Vec<Filled>,
    pub skipped: Vec<Skipped>,
}

/// Decide which fields to fill, with what, and which to leave for the person.
pub fn plan_fields(fields: &[FormField], answers: &Answers) -> Plan {
    let mut steps: Vec<Step> = Vec::new();
    let mut filled: Vec<Filled> = Vec::new();
    let mut skipped: Vec<Skipped> = Vec::new();
    let mut approved = answers.approved.clone();
    for field in fields {
        let kind = classify_field(&field.label);
        let skip = |reason: &str| Skipped {
            label: field.label.clone(),
            required: field.required,
            reason: reason.to_string(),
        };
        if let Some(list) = &mut approved {
            // A form can ask the same thing twice, so each answer is used once, in order.
            let at = list.iter().position(|(q, _)| *q == field.label);
            let answer = at.map(|i| list.remove(i).1).filter(|a| !a.is_empty());
            let fits = |a: &str| match &field.input {
                Input::Select(options) => options.iter().any(|o| o == a),
                Input::Several(options) => a.lines().all(|l| options.iter().any(|o| o == l)),
                Input::Checkbox => a == "yes",
                Input::File => false,
                _ => true,
            };
            match answer {
                Some(a) if fits(&a) => {
                    steps.push(Step {
                        field_id: field.id.clone(),
                        action: Action::Fill(a.clone()),
                    });
                    filled.push(Filled {
                        label: field.label.clone(),
                        value: a.replace('\n', ", "),
                        kind,
                        review: false,
                    });
                    continue;
                }
                Some(_) => {
                    skipped.push(skip("the choices changed since you approved this"));
                    continue;
                }
                None if !plain(field) => {
                    skipped.push(skip("you have not approved an answer to this"));
                    continue;
                }
                None => {}
            }
        }
        match agreement(&field.label, &field.input, answers) {
            Some(Agreement::Accept(value)) => {
                steps.push(Step {
                    field_id: field.id.clone(),
                    action: Action::Fill(value.clone()),
                });
                filled.push(Filled {
                    label: field.label.clone(),
                    value,
                    kind: FieldKind::Agreement,
                    review: true,
                });
                continue;
            }
            // "Please confirm you are authorized to work here" with a Yes and a No is a question.
            Some(Agreement::Theirs)
                if kind == FieldKind::Unknown
                    || !matches!(&field.input, Input::Select(o) if o.len() > 1) =>
            {
                skipped.push(skip(
                    "this asks you to agree to something, so please read it",
                ));
                continue;
            }
            // Any other box is one of several choices, named by its own label and not the question.
            _ if field.input == Input::Checkbox => {
                skipped.push(skip("not recognised"));
                continue;
            }
            // Only what the person saved for this very question; the rest is for them to pick.
            _ if matches!(field.input, Input::Several(_))
                && !matches!(kind, FieldKind::Sensitive | FieldKind::HearAbout) =>
            {
                skipped.push(skip("tick the ones that fit you"));
                continue;
            }
            _ => {}
        }
        // Uploads.
        if field.input == Input::File {
            let path = match kind {
                FieldKind::ResumeUpload => answers.resume_pdf.as_deref(),
                FieldKind::CoverLetter => answers.cover_letter_pdf.as_deref(),
                _ => None,
            };
            match path {
                Some(p) => {
                    steps.push(Step {
                        field_id: field.id.clone(),
                        action: Action::Upload(p.to_string()),
                    });
                    filled.push(Filled {
                        label: field.label.clone(),
                        value: p.to_string(),
                        kind,
                        review: false,
                    });
                }
                None => skipped.push(skip("no document to upload")),
            }
            continue;
        }
        let (value, review) = match kind {
            FieldKind::FirstName => (non_empty(&answers.first_name), false),
            FieldKind::LastName => (non_empty(&answers.last_name), false),
            FieldKind::FullName => (non_empty(&answers.full_name()), false),
            FieldKind::Email => (non_empty(&answers.email), false),
            FieldKind::Phone => (non_empty(&answers.phone), false),
            FieldKind::City if field.input == Input::Search => (answers.place(), false),
            FieldKind::City => (non_empty(&answers.city), false),
            FieldKind::State => (non_empty(&answers.state), false),
            FieldKind::Country => (non_empty(&answers.country), false),
            FieldKind::PreferredName => (non_empty(&answers.first_name), false),
            FieldKind::CurrentCompany => (non_empty(&answers.current_company), false),
            FieldKind::CurrentTitle => (non_empty(&answers.current_title), false),
            FieldKind::Adult => (answers.saved.get(ADULT).cloned(), false),
            FieldKind::Relocate => (answers.saved.get(RELOCATE).cloned(), false),
            FieldKind::Onsite => (answers.saved.get(ONSITE).cloned(), false),
            FieldKind::HearAbout => (answers.saved.get(HEAR_ABOUT).cloned(), false),
            FieldKind::WorkedHere => (answers.worked_here(&field.label), true),
            FieldKind::LinkedIn => (non_empty(&answers.linkedin), false),
            FieldKind::Website => (non_empty(&answers.website), false),
            FieldKind::Sensitive | FieldKind::Salary => {
                (answers.saved_for(&field.label).map(str::to_string), true)
            }
            FieldKind::ResumeUpload
            | FieldKind::CoverLetter
            | FieldKind::Agreement
            | FieldKind::Unknown => (None, false),
        };
        let Some(mut value) = value else {
            let why = match kind {
                FieldKind::Sensitive | FieldKind::Salary => "needs an answer you saved",
                FieldKind::Unknown => "not recognised",
                _ => "nothing saved for this",
            };
            skipped.push(skip(why));
            continue;
        };
        // A dropdown only accepts one of its options.
        if let Input::Select(options) | Input::Several(options) = &field.input {
            let picked = match answers
                .saved_entry(&field.label)
                .filter(|_| kind == FieldKind::Sensitive || kind == FieldKind::Salary)
            {
                Some((key, saved)) => pick_saved(options, &field.label, key, saved, answers),
                None if kind == FieldKind::HearAbout => pick_source(options, &value),
                None if kind == FieldKind::State => {
                    pick(options, &value).or_else(|| pick(options, short_state(&value)?))
                }
                None => pick(options, &value),
            };
            match picked {
                Some(o) => value = o,
                None => {
                    skipped.push(skip("no matching choice in the list"));
                    continue;
                }
            }
        }
        steps.push(Step {
            field_id: field.id.clone(),
            action: Action::Fill(value.clone()),
        });
        filled.push(Filled {
            label: field.label.clone(),
            value,
            kind,
            review,
        });
    }
    Plan {
        steps,
        filled,
        skipped,
    }
}

fn non_empty(s: &str) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_string())
}

#[cfg(test)]
mod tests;
