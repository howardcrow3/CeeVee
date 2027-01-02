//! The task framework: a versioned prompt, a JSON Schema for the answer, and a runner that
//! renders the prompt, constrains the model with a grammar, parses and validates the output, and
//! retries once with the error when the model still gets it wrong (TECHNICAL_PLAN section 5).
//!
//! Prompts live in `prompts/` and are compiled in. Change a prompt's text, bump its `version`;
//! stored results record the version they came from.

use ceevee_core::{Error, Result};
use serde::de::DeserializeOwned;
use serde_json::Value;

use crate::backend::GenerateRequest;
use crate::grammar::json_schema_to_gbnf;
use crate::validate::{repair, validate};
use crate::worker::{ModelWorker, Priority};

/// How many times the model is asked before the task fails.
const MAX_ATTEMPTS: u32 = 2;

pub struct TaskSpec {
    pub id: &'static str,
    pub version: u32,
    /// Prompt text with `{{name}}` placeholders.
    pub prompt: &'static str,
    /// JSON Schema for the answer, as JSON text.
    pub schema: &'static str,
    pub max_tokens: u32,
    pub temperature: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TaskOutput<T> {
    pub value: T,
    /// The model's raw text for the accepted attempt.
    pub raw: String,
    pub attempts: u32,
    pub task_id: &'static str,
    pub version: u32,
}

/// Fill `{{name}}` placeholders. A missing variable or a leftover placeholder is an error, so a
/// typo never reaches the model. Values are inserted as is and are not scanned again.
pub fn render(template: &str, vars: &[(&str, &str)]) -> Result<String> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after = &rest[start + 2..];
        let end = after
            .find("}}")
            .ok_or_else(|| Error::Invalid("unclosed {{ in prompt template".into()))?;
        let name = after[..end].trim();
        let value = vars
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| *v)
            .ok_or_else(|| Error::Invalid(format!("prompt variable \"{name}\" not provided")))?;
        out.push_str(value);
        rest = &after[end + 2..];
    }
    out.push_str(rest);
    Ok(out)
}

impl TaskSpec {
    pub fn schema_value(&self) -> Result<Value> {
        serde_json::from_str(self.schema)
            .map_err(|e| Error::Invalid(format!("task {} schema is not JSON: {e}", self.id)))
    }

    pub fn grammar(&self) -> Result<String> {
        json_schema_to_gbnf(&self.schema_value()?)
    }
}

/// Parse and validate model text against the task's schema, then convert to `T`.
pub fn parse_output<T: DeserializeOwned>(
    schema: &Value,
    raw: &str,
) -> std::result::Result<T, String> {
    let mut value: Value =
        serde_json::from_str(raw.trim()).map_err(|e| format!("not valid JSON: {e}"))?;
    repair(schema, &mut value);
    validate(schema, &value)?;
    serde_json::from_value(value).map_err(|e| format!("does not fit the expected type: {e}"))
}

/// Run a task on the model worker.
pub async fn run<T: DeserializeOwned>(
    worker: &ModelWorker,
    spec: &TaskSpec,
    vars: &[(&str, &str)],
    priority: Priority,
) -> Result<TaskOutput<T>> {
    let schema = spec.schema_value()?;
    let grammar = spec.grammar()?;
    let base = render(spec.prompt, vars)?;
    run_prompt(
        worker,
        &Prepared {
            id: spec.id,
            version: spec.version,
            schema: &schema,
            grammar: &grammar,
            prompt: &base,
            max_tokens: spec.max_tokens,
            temperature: spec.temperature,
        },
        priority,
    )
    .await
}

/// A task whose prompt and schema were built at run time, such as a form's fields.
pub struct Prepared<'a> {
    pub id: &'static str,
    pub version: u32,
    pub schema: &'a Value,
    pub grammar: &'a str,
    pub prompt: &'a str,
    pub max_tokens: u32,
    pub temperature: f32,
}

/// Ask with a ready prompt, schema and grammar; retry once with the error on a bad answer.
pub async fn run_prompt<T: DeserializeOwned>(
    worker: &ModelWorker,
    task: &Prepared<'_>,
    priority: Priority,
) -> Result<TaskOutput<T>> {
    let base = task.prompt;
    let mut prompt = base.to_owned();
    let mut last_problem = String::new();
    let mut last_raw = String::new();
    for attempt in 1..=MAX_ATTEMPTS {
        let mut req = GenerateRequest::new(prompt.clone());
        req.grammar = Some(task.grammar.to_owned());
        req.max_tokens = task.max_tokens;
        req.temperature = task.temperature;
        req.task = Some(task.id.to_owned());
        req.schema = Some(task.schema.clone());
        let job = worker.submit(priority, req, None);
        let raw = job
            .result
            .await
            .map_err(|_| Error::Other("model worker stopped".into()))??;
        match parse_output::<T>(task.schema, &raw) {
            Ok(value) => {
                return Ok(TaskOutput {
                    value,
                    raw,
                    attempts: attempt,
                    task_id: task.id,
                    version: task.version,
                })
            }
            Err(problem) => {
                prompt = format!(
                    "{base}\n\nYour previous answer was rejected: {problem}\nAnswer again with JSON that fixes this."
                );
                tracing::warn!("task {} attempt {attempt} rejected: {problem}", task.id);
                last_problem = problem;
                last_raw = raw;
            }
        }
    }
    // Keep what the model did give us: if the answer fits the type, use it and skip the schema's
    // fine print rather than lose the whole answer.
    if task.schema.get("x-lenient").and_then(Value::as_bool) == Some(true) {
        if let Ok(value) = serde_json::from_str::<T>(last_raw.trim()) {
            return Ok(TaskOutput {
                value,
                raw: last_raw,
                attempts: MAX_ATTEMPTS,
                task_id: task.id,
                version: task.version,
            });
        }
    }
    Err(Error::Invalid(format!(
        "task {} failed after {MAX_ATTEMPTS} attempts: {last_problem}",
        task.id
    )))
}

/// Extract the facts a posting states (title, company, pay, skills).
pub const EXTRACT_POSTING: TaskSpec = TaskSpec {
    id: "extract_posting",
    version: 1,
    prompt: include_str!("../prompts/extract_posting.md"),
    schema: include_str!("../prompts/extract_posting.schema.json"),
    max_tokens: 600,
    temperature: 0.0,
};

/// Copy the facts of a resume's text into a structured record. Long resumes are read in one
/// piece, so the caller must keep the text within the model's window.
pub const IMPORT_RESUME: TaskSpec = TaskSpec {
    id: "import_resume",
    version: 1,
    prompt: include_str!("../prompts/import_resume.md"),
    schema: include_str!("../prompts/import_resume.schema.json"),
    max_tokens: 1800,
    temperature: 0.0,
};

/// Score how well a profile fits a posting, with reasons and gaps.
pub const SCORE_MATCH: TaskSpec = TaskSpec {
    id: "score_match",
    version: 1,
    prompt: include_str!("../prompts/score_match.md"),
    schema: include_str!("../prompts/score_match.schema.json"),
    max_tokens: 500,
    temperature: 0.0,
};

/// Write a cover letter from facts in the profile and posting. The caller runs the fact guard on
/// the result before saving it.
pub const WRITE_COVER_LETTER: TaskSpec = TaskSpec {
    id: "write_cover_letter",
    version: 1,
    prompt: include_str!("../prompts/write_cover_letter.md"),
    schema: include_str!("../prompts/write_cover_letter.schema.json"),
    max_tokens: 900,
    temperature: 0.3,
};

/// Answer one written question on an application form. The caller runs the fact guard on the result
/// and shows it to the person before it is sent.
pub const ANSWER_QUESTION: TaskSpec = TaskSpec {
    id: "answer_question",
    version: 1,
    prompt: include_str!("../prompts/answer_question.md"),
    schema: include_str!("../prompts/answer_question.schema.json"),
    max_tokens: 500,
    temperature: 0.3,
};

/// Say what kind of message an employer email is, whether it needs a reply, and any interview
/// time. The answer can only choose a label; it cannot trigger an action.
pub const LABEL_EMAIL: TaskSpec = TaskSpec {
    id: "label_email",
    version: 2,
    prompt: include_str!("../prompts/label_email.md"),
    schema: include_str!("../prompts/label_email.schema.json"),
    max_tokens: 300,
    temperature: 0.0,
};

/// Write a short reply to an employer email. The caller runs the fact guard on the result.
pub const DRAFT_REPLY: TaskSpec = TaskSpec {
    id: "draft_reply",
    version: 1,
    prompt: include_str!("../prompts/draft_reply.md"),
    schema: include_str!("../prompts/draft_reply.schema.json"),
    max_tokens: 400,
    temperature: 0.3,
};

/// Select and order the content of a resume for a posting, without adding anything. The answer
/// has the same shape as `import_resume`'s. The caller runs the fact guard on the result.
pub const TAILOR_RESUME: TaskSpec = TaskSpec {
    id: "tailor_resume",
    version: 1,
    prompt: include_str!("../prompts/tailor_resume.md"),
    schema: include_str!("../prompts/tailor_resume.schema.json"),
    max_tokens: 1800,
    temperature: 0.0,
};

/// Five likely interview questions for a job, grounded in the posting and the profile.
pub const INTERVIEW_QUESTIONS: TaskSpec = TaskSpec {
    id: "interview_questions",
    version: 1,
    prompt: include_str!("../prompts/interview_questions.md"),
    schema: include_str!("../prompts/interview_questions.schema.json"),
    max_tokens: 400,
    temperature: 0.4,
};

/// Short coaching feedback on one practice answer. Advice only; nothing is saved by the task.
pub const INTERVIEW_FEEDBACK: TaskSpec = TaskSpec {
    id: "interview_feedback",
    version: 1,
    prompt: include_str!("../prompts/interview_feedback.md"),
    schema: include_str!("../prompts/interview_feedback.schema.json"),
    max_tokens: 450,
    temperature: 0.3,
};

/// The interview guide: an opening line, stories to tell and likely questions, each tied to a
/// numbered fact from the person's work history.
pub const INTERVIEW_GUIDE: TaskSpec = TaskSpec {
    id: "interview_guide",
    version: 1,
    prompt: include_str!("../prompts/interview_guide.md"),
    schema: include_str!("../prompts/interview_guide.schema.json"),
    max_tokens: 1200,
    temperature: 0.4,
};

/// What a company does and a few facts about it, from its posting and its own website.
pub const INTERVIEW_ABOUT: TaskSpec = TaskSpec {
    id: "interview_about",
    version: 1,
    prompt: include_str!("../prompts/interview_about.md"),
    schema: include_str!("../prompts/interview_about.schema.json"),
    max_tokens: 700,
    temperature: 0.0,
};

/// How to bring up each recent news story about the company in the interview.
pub const INTERVIEW_NEWS: TaskSpec = TaskSpec {
    id: "interview_news",
    version: 1,
    prompt: include_str!("../prompts/interview_news.md"),
    schema: include_str!("../prompts/interview_news.schema.json"),
    max_tokens: 500,
    temperature: 0.2,
};

/// How an employer's hiring process goes and who the interviewers are, with the words that say so.
pub const INTERVIEW_PROCESS: TaskSpec = TaskSpec {
    id: "interview_process",
    version: 1,
    prompt: include_str!("../prompts/interview_process.md"),
    schema: include_str!("../prompts/interview_process.schema.json"),
    max_tokens: 1100,
    temperature: 0.0,
};

/// What to ask each interviewer.
pub const INTERVIEW_ASKS: TaskSpec = TaskSpec {
    id: "interview_asks",
    version: 1,
    prompt: include_str!("../prompts/interview_asks.md"),
    schema: include_str!("../prompts/interview_asks.schema.json"),
    max_tokens: 1200,
    temperature: 0.4,
};

#[cfg(test)]
mod tests;

/// Answer a question in the app's chat. The prompt is the chat's own system prompt (the same file
/// the desktop app reads), so the evals test what people really get. Free text in the app; the
/// eval asks for it inside a `reply` field so it can be checked.
pub const CHAT_ANSWER: TaskSpec = TaskSpec {
    id: "chat_answer",
    version: 1,
    prompt: concat!(
        include_str!("../prompts/chat_system.md"),
        include_str!("../prompts/chat_answer.md")
    ),
    schema: include_str!("../prompts/chat_answer.schema.json"),
    max_tokens: 400,
    temperature: 0.0,
};
