//! Chat-to-form: the person describes something in chat, the model fills in the matching form,
//! and the person corrects it in chat or in the form. One mechanism serves every form.
//!
//! A [`FormSpec`] lists a form's fields. [`fill`] shows the model the form as it stands now (so
//! edits made by hand are never lost), the recent talk and the new message, and constrains the
//! answer to a schema built from the fields: a short reply plus, for each field, a new value or
//! null for "leave it". [`apply`] checks and cleans those values. Nothing is saved here: the
//! caller shows the result in the form and saves only when the person confirms.

use ceevee_core::{Error, Result};
use serde::Deserialize;
use serde_json::{json, Map, Value};

use crate::grammar::json_schema_to_gbnf;
use crate::task::{run_prompt, Prepared};
use crate::worker::{ModelWorker, Priority};

/// Longest a single list or text value may be, so a runaway answer cannot fill the form.
const MAX_ITEMS: usize = 20;
const MAX_TEXT: usize = 120;

#[derive(Debug, Clone, PartialEq)]
pub enum FieldKind {
    /// One line of text.
    Text,
    /// A list of short entries.
    List,
    /// Yes or no.
    Bool,
    /// Whole dollars; 0 means none.
    Money,
    /// One of the listed words.
    Choice(Vec<&'static str>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldSpec {
    pub key: &'static str,
    pub label: &'static str,
    /// What belongs here, in a sentence the model reads.
    pub hint: &'static str,
    pub kind: FieldKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FormSpec {
    pub id: &'static str,
    /// What the form is for, as a noun phrase ("a job type").
    pub about: &'static str,
    pub fields: Vec<FieldSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    pub from_person: bool,
    pub text: String,
}

/// What came back from one chat turn.
#[derive(Debug, Clone, PartialEq)]
pub struct FormTurn {
    /// What CeeVee says.
    pub reply: String,
    /// The whole form after the changes.
    pub values: Map<String, Value>,
    /// Keys that changed, in form order, so the form can mark them.
    pub changed: Vec<String>,
    /// Values that were dropped, in plain words.
    pub notes: Vec<String>,
}

#[derive(Deserialize)]
struct Answer {
    reply: String,
    changes: Map<String, Value>,
}

impl FieldKind {
    fn schema(&self) -> Value {
        match self {
            FieldKind::Text => json!({"type": ["string", "null"], "maxLength": MAX_TEXT}),
            FieldKind::List => json!({
                "type": ["array", "null"],
                "items": {"type": "string", "maxLength": MAX_TEXT},
                "maxItems": MAX_ITEMS
            }),
            FieldKind::Bool => json!({"type": ["boolean", "null"]}),
            FieldKind::Money => json!({"type": ["integer", "null"], "minimum": 0}),
            FieldKind::Choice(opts) => {
                let mut all: Vec<Value> = opts.iter().map(|o| json!(o)).collect();
                all.push(Value::Null);
                json!({"enum": all})
            }
        }
    }

    fn describe(&self) -> String {
        match self {
            FieldKind::Text => "text".into(),
            FieldKind::List => "list of short entries".into(),
            FieldKind::Bool => "true or false".into(),
            FieldKind::Money => "whole dollars a year, 0 for none".into(),
            FieldKind::Choice(o) => format!("one of: {}", o.join(", ")),
        }
    }
}

impl FormSpec {
    /// The JSON Schema the model's answer must follow.
    pub fn schema(&self) -> Value {
        let mut props = Map::new();
        let mut keys = vec![];
        for f in &self.fields {
            props.insert(f.key.into(), f.kind.schema());
            keys.push(json!(f.key));
        }
        json!({
            "type": "object",
            "required": ["reply", "changes"],
            "properties": {
                "reply": {"type": "string", "maxLength": 400},
                "changes": {"type": "object", "required": keys, "properties": props}
            }
        })
    }

    /// The form's current values, with every missing field set to its empty value.
    pub fn complete(&self, values: &Map<String, Value>) -> Map<String, Value> {
        let mut out = Map::new();
        for f in &self.fields {
            let v = values.get(f.key).and_then(|v| clean(&f.kind, v));
            out.insert(f.key.into(), v.unwrap_or_else(|| empty(&f.kind)));
        }
        out
    }

    /// The prompt for one turn.
    pub fn prompt(&self, current: &Map<String, Value>, history: &[Turn], message: &str) -> String {
        let fields: Vec<String> = self
            .fields
            .iter()
            .map(|f| {
                let now = current.get(f.key).cloned().unwrap_or(Value::Null);
                format!(
                    "- {key} ({label}; {kind}): {hint} Now: {now}",
                    key = f.key,
                    label = f.label,
                    kind = f.kind.describe(),
                    hint = f.hint,
                )
            })
            .collect();
        let talk: Vec<String> = history
            .iter()
            .rev()
            .take(6)
            .rev()
            .map(|t| {
                let who = if t.from_person { "Person" } else { "CeeVee" };
                format!("{who}: {}", clip(&t.text, 500))
            })
            .collect();
        let mut out = format!(
            "You help a job seeker fill in a form for {about} by chatting. Read what the person \
says and set the fields it tells you. The \"Now\" value is what the form holds right now, which \
may include things the person typed by hand.\n\n\
Rules:\n\
- Put a new value in \"changes\" only for a field the person's message speaks to. Use null for \
every other field to leave it alone.\n\
- A list replaces the old list, so when adding to a list, include the entries already there.\n\
- Never invent facts. Fill only what the person said or clearly meant.\n\
- \"reply\" is one to three plain sentences to the person, in the second person (\"I added ...\"). \
Say what you filled in. If something important is still empty, ask for the one most useful thing. \
Say they can change anything here in the chat or in the form.\n\n\
Fields:\n{fields}\n\n",
            about = self.about,
            fields = fields.join("\n"),
        );
        if !talk.is_empty() {
            out.push_str(&format!("Conversation so far:\n{}\n\n", talk.join("\n")));
        }
        out.push_str(&format!("Person: {}\nAnswer:", clip(message, 800)));
        out
    }
}

fn clip(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        s.to_owned()
    } else {
        let head: String = s.chars().take(max).collect();
        format!("{head}...")
    }
}

fn empty(kind: &FieldKind) -> Value {
    match kind {
        FieldKind::Text => json!(""),
        FieldKind::List => json!([]),
        FieldKind::Bool => json!(false),
        FieldKind::Money => json!(0),
        FieldKind::Choice(o) => json!(o.first().copied().unwrap_or("")),
    }
}

/// A value fit for the field, or `None` when it does not fit.
fn clean(kind: &FieldKind, v: &Value) -> Option<Value> {
    match (kind, v) {
        (FieldKind::Text, Value::String(s)) => Some(json!(clip(
            &s.split_whitespace().collect::<Vec<_>>().join(" "),
            MAX_TEXT
        ))),
        (FieldKind::List, Value::Array(a)) => {
            let mut out: Vec<String> = vec![];
            for item in a {
                let Some(s) = item.as_str() else { continue };
                let s = s.split_whitespace().collect::<Vec<_>>().join(" ");
                if s.is_empty() || out.iter().any(|o| o.eq_ignore_ascii_case(&s)) {
                    continue;
                }
                out.push(clip(&s, MAX_TEXT));
                if out.len() == MAX_ITEMS {
                    break;
                }
            }
            Some(json!(out))
        }
        (FieldKind::Bool, Value::Bool(b)) => Some(json!(b)),
        (FieldKind::Money, Value::Number(n)) => {
            let n = n
                .as_u64()
                .or_else(|| n.as_f64().filter(|f| *f >= 0.0).map(|f| f as u64))?;
            // Under $1,000 is not a yearly pay, so it counts as none.
            Some(json!(if n >= 1000 { n.min(10_000_000) } else { 0 }))
        }
        (FieldKind::Choice(opts), Value::String(s)) => opts
            .iter()
            .find(|o| o.eq_ignore_ascii_case(s.trim()))
            .map(|o| json!(o)),
        _ => None,
    }
}

/// Apply the model's changes to the current values. Null and unknown fields are skipped; a value
/// that does not fit its field is dropped and named in the notes.
pub fn apply(
    form: &FormSpec,
    current: &Map<String, Value>,
    changes: &Map<String, Value>,
) -> (Map<String, Value>, Vec<String>, Vec<String>) {
    let mut values = form.complete(current);
    let mut changed = vec![];
    let mut notes = vec![];
    for f in &form.fields {
        let Some(v) = changes.get(f.key) else {
            continue;
        };
        if v.is_null() {
            continue;
        }
        match clean(&f.kind, v) {
            Some(new) if values.get(f.key) != Some(&new) => {
                values.insert(f.key.into(), new);
                changed.push(f.key.to_owned());
            }
            Some(_) => {}
            None => notes.push(format!("I could not use that for {}.", f.label)),
        }
    }
    (values, changed, notes)
}

/// Run one chat turn against a form. Saves nothing.
pub async fn fill(
    worker: &ModelWorker,
    form: &FormSpec,
    current: &Map<String, Value>,
    history: &[Turn],
    message: &str,
) -> Result<FormTurn> {
    if message.trim().is_empty() {
        return Err(Error::Invalid("the message is empty".into()));
    }
    let now = form.complete(current);
    let schema = form.schema();
    let grammar = json_schema_to_gbnf(&schema)?;
    let prompt = form.prompt(&now, history, message);
    let out = run_prompt::<Answer>(
        worker,
        &Prepared {
            // Names of interviewers come from the employer's emails, so they follow that switch.
            id: match form.id {
                "interviewers" => "form_fill_interviewers",
                _ => "form_fill",
            },
            version: 1,
            schema: &schema,
            grammar: &grammar,
            prompt: &prompt,
            max_tokens: 700,
            temperature: 0.1,
        },
        Priority::Interactive,
    )
    .await?;
    let (values, changed, notes) = apply(form, &now, &out.value.changes);
    Ok(FormTurn {
        reply: out.value.reply.trim().to_owned(),
        values,
        changed,
        notes,
    })
}

#[cfg(test)]
mod tests;
