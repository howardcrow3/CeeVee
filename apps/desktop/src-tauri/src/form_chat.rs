//! Chat-to-form. The person talks, the local AI fills in the form beside the chat, and nothing
//! is saved until they confirm in the form. The mechanism is `ceevee_ai::formfill`; this file
//! lists the forms that can be filled by chatting. To add a form, add a `FormSpec` to
//! [`form_spec`] and give its page the shared chat-and-form layout.

use std::sync::Arc;

use ceevee_ai::formfill::{self, FieldKind, FieldSpec, FormSpec, Turn};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use specta::Type;

use crate::models::Engine;

/// The fields of a job type, as the person's own words fill them.
pub fn job_type_form() -> FormSpec {
    FormSpec {
        id: "job_type",
        about: "a job type, which is a saved search for one kind of job",
        fields: vec![
            FieldSpec {
                key: "name",
                label: "Name",
                hint: "A short name such as \"Product jobs in Denver\".",
                kind: FieldKind::Text,
            },
            FieldSpec {
                key: "titles",
                label: "Job titles",
                hint: "Job titles wanted, such as \"product manager\".",
                kind: FieldKind::List,
            },
            FieldSpec {
                key: "keywords",
                label: "Words the posting should mention",
                hint: "Skills or topics the posting should mention.",
                kind: FieldKind::List,
            },
            FieldSpec {
                key: "locations",
                label: "Places",
                hint: "Cities or regions wanted. Not the word remote; use the remote fields.",
                kind: FieldKind::List,
            },
            FieldSpec {
                key: "avoid",
                label: "Words to avoid",
                hint: "Words that rule a posting out, such as \"intern\".",
                kind: FieldKind::List,
            },
            FieldSpec {
                key: "remote_ok",
                label: "Remote jobs are fine",
                hint: "True if remote jobs are acceptable.",
                kind: FieldKind::Bool,
            },
            FieldSpec {
                key: "remote_only",
                label: "Only remote jobs",
                hint: "True only if the person wants nothing but remote jobs.",
                kind: FieldKind::Bool,
            },
            FieldSpec {
                key: "min_pay",
                label: "Lowest yearly pay",
                hint: "The lowest acceptable pay in whole dollars a year; \"120k\" is 120000.",
                kind: FieldKind::Money,
            },
        ],
    }
}

/// The fields of an application tracked by hand: a job applied to outside CeeVee.
pub fn application_form() -> FormSpec {
    FormSpec {
        id: "application",
        about: "a job application to track",
        fields: vec![
            FieldSpec {
                key: "company",
                label: "Company",
                hint: "The employer's name.",
                kind: FieldKind::Text,
            },
            FieldSpec {
                key: "title",
                label: "Job title",
                hint: "The title of the job applied for.",
                kind: FieldKind::Text,
            },
            FieldSpec {
                key: "status",
                label: "Status",
                hint: "Where it stands: sent means applied; use draft only if not yet sent.",
                kind: FieldKind::Choice(vec![
                    "sent",
                    "draft",
                    "screening",
                    "interview",
                    "offer",
                    "accepted",
                    "rejected",
                    "declined",
                    "withdrawn",
                ]),
            },
        ],
    }
}

/// The fields of a company to watch.
pub fn company_form() -> FormSpec {
    FormSpec {
        id: "company",
        about: "a company to watch for new jobs",
        fields: vec![
            FieldSpec {
                key: "name",
                label: "Company",
                hint: "The company's name, or its careers link if that is all the person gave.",
                kind: FieldKind::Text,
            },
            FieldSpec {
                key: "link",
                label: "Careers link",
                hint: "The web address of the company's careers page, exactly as given. Empty if none was given.",
                kind: FieldKind::Text,
            },
        ],
    }
}

/// The fields of a job added by hand, from a link.
pub fn add_job_form() -> FormSpec {
    FormSpec {
        id: "add_job",
        about: "a job to add to the list, usually from a link to its posting",
        fields: vec![
            FieldSpec {
                key: "url",
                label: "Link to the posting",
                hint: "The web address of the job posting, exactly as given.",
                kind: FieldKind::Text,
            },
            FieldSpec {
                key: "company",
                label: "Company",
                hint: "The employer's name.",
                kind: FieldKind::Text,
            },
            FieldSpec {
                key: "title",
                label: "Job title",
                hint: "The title of the job.",
                kind: FieldKind::Text,
            },
            FieldSpec {
                key: "location",
                label: "Place",
                hint: "Where the job is, or Remote.",
                kind: FieldKind::Text,
            },
            FieldSpec {
                key: "pay",
                label: "Pay",
                hint: "The pay as the posting states it, such as \"150000-180000 USD per year\".",
                kind: FieldKind::Text,
            },
        ],
    }
}

/// The basics of the profile, its links and its skills. Work history and education are edited in
/// the page's own lists, or filled from a resume.
pub fn profile_form() -> FormSpec {
    let text = |key, label, hint| FieldSpec {
        key,
        label,
        hint,
        kind: FieldKind::Text,
    };
    FormSpec {
        id: "profile",
        about: "the person's own profile, which every resume and cover letter is written from",
        fields: vec![
            text("full_name", "Name", "The person's full name."),
            text("headline", "Headline", "One line under the name, such as \"Senior data analyst\"."),
            text("email", "Email", "The email address to put on resumes."),
            text("phone", "Phone", "The phone number to put on resumes."),
            text("location", "Place", "City and state, such as \"Dayton, OH\"."),
            text("summary", "Summary", "Two or three sentences about the person's work, in the first person and without the word I."),
            FieldSpec {
                key: "links",
                label: "Links",
                hint: "Web addresses to show on resumes, such as LinkedIn, GitHub or a portfolio, exactly as given.",
                kind: FieldKind::List,
            },
            FieldSpec {
                key: "skills",
                label: "Skills",
                hint: "Skills, tools and languages, one short name each.",
                kind: FieldKind::List,
            },
        ]
        .into_iter()
        .chain(answer_fields())
        .collect(),
    }
}

/// What the chat reads and writes for a common question the person has not answered.
pub const NOT_ANSWERED: &str = "Not answered";

/// The common application questions (work authorization, visa, military, equal opportunity) as
/// chat fields. `answer_work_authorization` and so on. Left at "Not answered" unless the person
/// said it: the chat must never pick one of these for them.
fn answer_fields() -> Vec<FieldSpec> {
    ceevee_profile::answers::QUESTIONS
        .iter()
        .map(|q| {
            let key: &'static str = Box::leak(format!("answer_{}", q.id).into_boxed_str());
            let mut choices = vec![NOT_ANSWERED];
            choices.extend(q.options.iter().copied());
            FieldSpec {
                key,
                label: q.label,
                hint: "Set only when the person says it outright. Never guess; leave Not answered.",
                kind: FieldKind::Choice(choices),
            }
        })
        .collect()
}

/// One job on the profile's work history.
pub fn profile_job_form() -> FormSpec {
    let text = |key, label, hint| FieldSpec {
        key,
        label,
        hint,
        kind: FieldKind::Text,
    };
    FormSpec {
        id: "profile_job",
        about: "one job in the person's work history, for their resume",
        fields: vec![
            text("title", "Job title", "The title held, such as \"Senior data analyst\"."),
            text("organization", "Company", "The employer's name."),
            text("location", "Place", "Where the job was, or Remote."),
            text("start_date", "Started", "When it started as YYYY-MM, or YYYY if only the year is known."),
            text("end_date", "Ended", "When it ended as YYYY-MM, or empty if the person still works there."),
            FieldSpec {
                key: "bullets",
                label: "What you did",
                hint: "Achievements and duties, one short past-tense line each, starting with a verb. Use the person's own facts only.",
                kind: FieldKind::List,
            },
        ],
    }
}

/// One school or degree on the profile.
pub fn profile_school_form() -> FormSpec {
    let text = |key, label, hint| FieldSpec {
        key,
        label,
        hint,
        kind: FieldKind::Text,
    };
    FormSpec {
        id: "profile_school",
        about: "one school or degree in the person's education, for their resume",
        fields: vec![
            text(
                "title",
                "Degree",
                "The degree and field, such as \"B.S., Industrial Engineering\".",
            ),
            text("organization", "School", "The school's name."),
            text("start_date", "Started", "The year it started, if given."),
            text(
                "end_date",
                "Finished",
                "The year it finished or will finish.",
            ),
        ],
    }
}

/// Who the person will meet in an interview.
pub fn interviewers_form() -> FormSpec {
    FormSpec {
        id: "interviewers",
        about: "the people who will interview the person for one job",
        fields: vec![FieldSpec {
            key: "people",
            label: "Interviewers",
            hint: "One entry for each person as \"Name, job title\", or only the name when no job title is given. Keep everyone already listed unless told to remove or correct them.",
            kind: FieldKind::List,
        }],
    }
}

/// The form behind an id, or `None` for a form that cannot be filled by chat yet.
pub fn form_spec(id: &str) -> Option<FormSpec> {
    match id {
        "job_type" => Some(job_type_form()),
        "application" => Some(application_form()),
        "add_job" => Some(add_job_form()),
        "company" => Some(company_form()),
        "interviewers" => Some(interviewers_form()),
        "profile" => Some(profile_form()),
        "profile_job" => Some(profile_job_form()),
        "profile_school" => Some(profile_school_form()),
        _ => None,
    }
}

#[derive(Debug, Clone, Deserialize, Type)]
pub struct FormChatTurn {
    pub from_person: bool,
    pub text: String,
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct FormChatResult {
    /// What CeeVee says back.
    pub reply: String,
    /// The whole form after the changes, as a JSON object.
    pub values_json: String,
    /// Fields the chat changed, so the form can mark them.
    pub changed: Vec<String>,
    /// Anything that could not be used, in plain words.
    pub notes: Vec<String>,
}

fn parse_values(json: &str) -> Result<Map<String, Value>, String> {
    match serde_json::from_str::<Value>(json) {
        Ok(Value::Object(m)) => Ok(m),
        _ => Err("The form's values are not readable.".into()),
    }
}

/// Fill a form from what the person said. The form as it stands goes in, so edits made by hand
/// are kept. Saves nothing.
#[tauri::command]
#[specta::specta]
pub async fn form_chat(
    app: tauri::AppHandle,
    engine: tauri::State<'_, Arc<Engine>>,
    form: String,
    values_json: String,
    history: Vec<FormChatTurn>,
    message: String,
) -> Result<FormChatResult, String> {
    let spec = form_spec(&form).ok_or("That form cannot be filled by chat yet.")?;
    let current = parse_values(&values_json)?;
    let worker = crate::ai_cmd::worker(&app, &engine).await?;
    let turns: Vec<Turn> = history
        .into_iter()
        .map(|t| Turn {
            from_person: t.from_person,
            text: t.text,
        })
        .collect();
    let t = formfill::fill(&worker, &spec, &current, &turns, &message)
        .await
        .map_err(|e| e.to_string())?;
    Ok(FormChatResult {
        reply: t.reply,
        values_json: Value::Object(t.values).to_string(),
        changed: t.changed,
        notes: t.notes,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn job_type_form_matches_the_saved_fields() {
        let keys: Vec<&str> = job_type_form().fields.iter().map(|f| f.key).collect();
        assert_eq!(
            keys,
            [
                "name",
                "titles",
                "keywords",
                "locations",
                "avoid",
                "remote_ok",
                "remote_only",
                "min_pay"
            ]
        );
        assert!(form_spec("job_type").is_some() && form_spec("nope").is_none());
    }

    #[test]
    fn application_statuses_are_ones_the_app_accepts() {
        let f = application_form();
        let FieldKind::Choice(opts) = &f.fields[2].kind else {
            panic!()
        };
        for o in opts {
            assert!(ceevee_search::tracking::Status::parse(o).is_ok(), "{o}");
        }
    }

    #[test]
    fn a_company_to_watch_can_be_filled_by_chat() {
        let f = form_spec("company").expect("form is listed");
        let keys: Vec<_> = f.fields.iter().map(|x| x.key).collect();
        assert_eq!(keys, ["name", "link"]);
        assert!(ceevee_ai::grammar::json_schema_to_gbnf(&f.schema()).is_ok());
    }

    #[test]
    fn the_interviewers_can_be_filled_by_chat() {
        let f = form_spec("interviewers").expect("form is listed");
        assert_eq!(f.fields.len(), 1);
        assert!(ceevee_ai::grammar::json_schema_to_gbnf(&f.schema()).is_ok());
    }

    #[test]
    fn the_add_job_form_can_be_filled_by_chat() {
        let f = form_spec("add_job").expect("form is listed");
        let keys: Vec<_> = f.fields.iter().map(|x| x.key).collect();
        assert_eq!(keys, ["url", "company", "title", "location", "pay"]);
        assert!(f.schema().is_object());
    }

    #[test]
    fn the_profile_form_can_be_filled_by_chat() {
        let f = form_spec("profile").expect("form is listed");
        let keys: Vec<_> = f.fields.iter().map(|x| x.key).collect();
        assert_eq!(
            keys,
            [
                "full_name",
                "headline",
                "email",
                "phone",
                "location",
                "summary",
                "links",
                "skills",
                "answer_work_authorization",
                "answer_sponsorship",
                "answer_citizenship",
                "answer_military_service",
                "answer_veteran_status",
                "answer_gender",
                "answer_hispanic_latino",
                "answer_race",
                "answer_disability",
                "answer_adult",
                "answer_relocate",
                "answer_onsite",
                "answer_hear_about",
                "answer_worked_before",
                "answer_agree_privacy",
                "answer_agree_accurate"
            ]
        );
        assert!(ceevee_ai::grammar::json_schema_to_gbnf(&f.schema()).is_ok());
    }

    #[test]
    fn jobs_and_schools_can_be_filled_by_chat() {
        for (id, keys) in [
            (
                "profile_job",
                vec![
                    "title",
                    "organization",
                    "location",
                    "start_date",
                    "end_date",
                    "bullets",
                ],
            ),
            (
                "profile_school",
                vec!["title", "organization", "start_date", "end_date"],
            ),
        ] {
            let f = form_spec(id).expect("form is listed");
            assert_eq!(f.fields.iter().map(|x| x.key).collect::<Vec<_>>(), keys);
            assert!(ceevee_ai::grammar::json_schema_to_gbnf(&f.schema()).is_ok());
        }
    }

    #[test]
    fn the_schema_is_something_the_grammar_can_compile() {
        let s = job_type_form().schema();
        assert!(ceevee_ai::grammar::json_schema_to_gbnf(&s).is_ok());
    }

    #[test]
    fn unreadable_values_are_refused() {
        assert!(parse_values("[1]").is_err());
        assert!(parse_values("{\"name\":\"x\"}").is_ok());
    }
}
