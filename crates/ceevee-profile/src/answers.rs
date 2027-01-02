//! The common application questions that are the same on almost every form: work authorization,
//! visa, military, the voluntary equal-opportunity ones (race, gender, disability), and everyday ones
//! such as relocating or where you heard about the job.
//!
//! The person answers each once, on the Profile page or by chat. Every question is optional and
//! has a "Prefer not to answer" choice. A question left unanswered is never guessed by CeeVee: the
//! form field is left for the person. The answers are kept in the `fact` table on this computer,
//! flagged sensitive, and only the form filler reads them. They are not part of
//! [`crate::view::ProfileView`], so they are never put into a resume, sent to a cloud model, or
//! given to an outside app over MCP.

use ceevee_core::Error;
use ceevee_db::Db;
use serde::{Deserialize, Serialize};
use specta::Type;

use crate::repo::{self, Fact};

/// What is saved for "I would rather not say". The filler picks the form's matching choice.
pub const DECLINE: &str = "Prefer not to answer";

/// One common question.
pub struct Question {
    /// The id the answer is saved under.
    pub id: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
    pub options: &'static [&'static str],
    /// Phrases that show a form is asking this question, in lower case. Empty when the filler knows
    /// the question by its kind; the answer is then listed under the id.
    pub phrases: &'static [&'static str],
}

pub const QUESTIONS: &[Question] = &[
    Question {
        id: "work_authorization",
        label: "Authorized to work in the United States",
        hint: "Asked on almost every application.",
        options: &["Yes", "No"],
        phrases: &[
            "authorized to work",
            "authorised to work",
            "eligible to work",
            "right to work",
            "permitted to work",
            "authorization to work",
            "legally authorized",
            "legally work",
        ],
    },
    Question {
        id: "sponsorship",
        label: "Need visa sponsorship, now or in the future",
        hint: "Whether an employer would have to sponsor your work visa.",
        options: &["Yes", "No"],
        phrases: &["sponsorship", "visa sponsor", "sponsor you"],
    },
    Question {
        id: "citizenship",
        label: "Citizenship or visa status",
        hint: "Used when a form asks which status you work under.",
        options: &[
            "U.S. citizen",
            "Permanent resident (green card)",
            "Work visa (H-1B, L-1, TN or similar)",
            "Student visa (F-1 OPT or CPT)",
            "Other",
            DECLINE,
        ],
        phrases: &["citizenship", "visa status", "immigration status"],
    },
    Question {
        id: "military_service",
        label: "Served in the U.S. military",
        hint: "Some employers and the government ask.",
        options: &["Yes", "No", DECLINE],
        phrases: &[
            "military service",
            "served in the military",
            "military status",
            "military experience",
        ],
    },
    Question {
        id: "veteran_status",
        label: "Protected veteran status",
        hint: "A voluntary equal-opportunity question.",
        options: &[
            "I am a protected veteran",
            "I am not a protected veteran",
            DECLINE,
        ],
        phrases: &["veteran"],
    },
    Question {
        id: "gender",
        label: "Gender",
        hint: "A voluntary equal-opportunity question.",
        options: &["Man", "Woman", "Non-binary", DECLINE],
        phrases: &["gender"],
    },
    Question {
        id: "hispanic_latino",
        label: "Hispanic or Latino",
        hint: "A voluntary equal-opportunity question.",
        options: &["Yes", "No", DECLINE],
        phrases: &["hispanic", "latino", "latinx"],
    },
    Question {
        id: "race",
        label: "Race",
        hint: "A voluntary equal-opportunity question.",
        options: &[
            "American Indian or Alaska Native",
            "Asian",
            "Black or African American",
            "Native Hawaiian or Other Pacific Islander",
            "White",
            "Two or more races",
            DECLINE,
        ],
        phrases: &[
            "race/ethnicity",
            "race or ethnicity",
            "race and ethnicity",
            "your race",
            "ethnic",
            "race",
        ],
    },
    Question {
        id: "disability",
        label: "Disability",
        hint: "A voluntary equal-opportunity question.",
        options: &[
            "Yes, I have a disability",
            "No, I do not have a disability",
            DECLINE,
        ],
        phrases: &["disability"],
    },
    Question {
        id: "adult",
        label: "At least 18 years old",
        hint: "Many employers ask.",
        options: &["Yes", "No"],
        phrases: &[],
    },
    Question {
        id: "relocate",
        label: "Willing to relocate",
        hint: "Used when a form asks if you would move for the job.",
        options: &["Yes", "No"],
        phrases: &[],
    },
    Question {
        id: "onsite",
        label: "Can work from the office, all or part of the week",
        hint: "Used when a form asks about office or hybrid days.",
        options: &["Yes", "No"],
        phrases: &[],
    },
    Question {
        id: "hear_about",
        label: "How you usually hear about jobs",
        hint: "The answer to \"How did you hear about us?\"",
        options: &[
            "Company website",
            "LinkedIn",
            "Indeed",
            "Job board",
            "Other",
        ],
        phrases: &[],
    },
    Question {
        id: "worked_before",
        label: "When asked if you worked at that company before",
        hint: "CeeVee can look at the jobs in your profile and answer yes or no.",
        options: &["Answer from my work history"],
        phrases: &[],
    },
    Question {
        id: "agree_privacy",
        label: "When asked to accept an employer's privacy notice",
        hint:
            "You will still see it in the list to check. Anything with other terms is left for you.",
        options: &["Accept it for me"],
        phrases: &[],
    },
    Question {
        id: "agree_accurate",
        label: "When asked to confirm your answers are true",
        hint: "Pick this only if you read your answers before you send them.",
        options: &["Accept it for me"],
        phrases: &[],
    },
];

/// One question and the answer saved for it. An empty `value` means not answered.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct AnswerView {
    pub id: String,
    pub label: String,
    pub hint: String,
    pub options: Vec<String>,
    pub value: String,
}

/// An answer to save. An empty `value` clears it.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct AnswerSet {
    pub id: String,
    pub value: String,
}

fn question(id: &str) -> Option<&'static Question> {
    QUESTIONS.iter().find(|q| q.id == id)
}

/// Every common question with the saved answer, in the order the page shows them.
pub async fn load(db: &Db) -> Result<Vec<AnswerView>, String> {
    let facts = repo::list_facts(db).await.map_err(|e| e.to_string())?;
    Ok(QUESTIONS
        .iter()
        .map(|q| AnswerView {
            id: q.id.into(),
            label: q.label.into(),
            hint: q.hint.into(),
            options: q.options.iter().map(|o| (*o).into()).collect(),
            value: facts
                .iter()
                .find(|f| f.question_key == q.id)
                .filter(|f| q.options.contains(&f.answer.as_str()))
                .map(|f| f.answer.clone())
                .unwrap_or_default(),
        })
        .collect())
}

/// Save the answers given and clear the ones sent empty. A question not listed is left alone.
/// Nothing is saved if any answer is not one of the question's choices.
pub async fn store(db: &Db, answers: &[AnswerSet]) -> Result<(), String> {
    for a in answers {
        let q = question(&a.id).ok_or_else(|| format!("There is no question called {}.", a.id))?;
        if !a.value.is_empty() && !q.options.contains(&a.value.as_str()) {
            return Err(format!(
                "\"{}\" is not a choice for \"{}\".",
                a.value, q.label
            ));
        }
    }
    for a in answers {
        if a.value.is_empty() {
            repo::delete_fact(db, &a.id)
                .await
                .map_err(|e: Error| e.to_string())?;
        } else {
            let fact = Fact {
                question_key: a.id.clone(),
                answer: a.value.clone(),
                sensitive: true,
            };
            repo::set_fact(db, &fact).await.map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// The saved answers as the phrases a form field's label is matched against, for the form
/// filler. A common question's answer is listed under each phrase that identifies the question;
/// any other saved answer is passed through as it is.
pub fn for_forms(facts: &[Fact]) -> Vec<(String, String)> {
    let mut out = vec![];
    for f in facts {
        match question(&f.question_key) {
            Some(q) if q.phrases.is_empty() => out.push((q.id.to_string(), f.answer.clone())),
            Some(q) => out.extend(
                q.phrases
                    .iter()
                    .map(|p| ((*p).to_string(), f.answer.clone())),
            ),
            None => out.push((f.question_key.clone(), f.answer.clone())),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn answers_start_empty_save_and_clear() {
        let db = Db::open_in_memory().await.unwrap();
        assert!(load(&db).await.unwrap().iter().all(|a| a.value.is_empty()));
        let set = |id: &str, v: &str| AnswerSet {
            id: id.into(),
            value: v.into(),
        };
        store(
            &db,
            &[set("work_authorization", "Yes"), set("race", DECLINE)],
        )
        .await
        .unwrap();
        let got = load(&db).await.unwrap();
        let v = |id: &str| got.iter().find(|a| a.id == id).unwrap().value.clone();
        assert_eq!(v("work_authorization"), "Yes");
        assert_eq!(v("race"), DECLINE);
        assert_eq!(v("gender"), "");
        store(&db, &[set("work_authorization", "")]).await.unwrap();
        let again = load(&db).await.unwrap();
        assert_eq!(
            again
                .iter()
                .find(|a| a.id == "work_authorization")
                .unwrap()
                .value,
            ""
        );
    }

    #[tokio::test]
    async fn a_value_that_is_not_a_choice_saves_nothing() {
        let db = Db::open_in_memory().await.unwrap();
        let set = |id: &str, v: &str| AnswerSet {
            id: id.into(),
            value: v.into(),
        };
        assert!(store(&db, &[set("gender", "Woman"), set("race", "Purple")])
            .await
            .is_err());
        assert!(store(&db, &[set("nope", "Yes")]).await.is_err());
        assert!(load(&db).await.unwrap().iter().all(|a| a.value.is_empty()));
    }

    #[tokio::test]
    async fn saved_answers_are_flagged_sensitive_and_matched_by_phrase() {
        let db = Db::open_in_memory().await.unwrap();
        store(
            &db,
            &[AnswerSet {
                id: "veteran_status".into(),
                value: DECLINE.into(),
            }],
        )
        .await
        .unwrap();
        let facts = repo::list_facts(&db).await.unwrap();
        assert!(facts.iter().all(|f| f.sensitive));
        let pairs = for_forms(&facts);
        assert!(pairs.contains(&("veteran".to_string(), DECLINE.to_string())));
    }

    #[test]
    fn choices_are_unique_and_phrases_lower_case() {
        for q in QUESTIONS {
            let mut o = q.options.to_vec();
            o.sort_unstable();
            o.dedup();
            assert_eq!(o.len(), q.options.len(), "{}", q.id);
            assert!(q.phrases.iter().all(|p| *p == p.to_lowercase()), "{}", q.id);
        }
    }
}
