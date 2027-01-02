use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::*;
use crate::backend::{GenerateRequest, LlmBackend};
use crate::grammar::json_schema_to_gbnf;
use crate::validate::validate;

struct Scripted {
    answers: Vec<String>,
    prompts: Arc<Mutex<Vec<String>>>,
}

impl LlmBackend for Scripted {
    fn load(&mut self) -> Result<()> {
        Ok(())
    }
    fn unload(&mut self) {}
    fn is_loaded(&self) -> bool {
        true
    }
    fn generate(
        &mut self,
        req: &GenerateRequest,
        _cancel: &AtomicBool,
        _on_token: &mut dyn FnMut(&str),
    ) -> Result<String> {
        assert!(req.grammar.is_some());
        self.prompts.lock().unwrap().push(req.prompt.clone());
        Ok(self.answers.remove(0))
    }
}

fn worker(answers: &[&str]) -> (ModelWorker, Arc<Mutex<Vec<String>>>) {
    let prompts = Arc::new(Mutex::new(vec![]));
    let w = ModelWorker::spawn(
        Scripted {
            answers: answers.iter().map(|s| s.to_string()).collect(),
            prompts: prompts.clone(),
        },
        Duration::from_secs(60),
    );
    (w, prompts)
}

fn form() -> FormSpec {
    FormSpec {
        id: "t",
        about: "a job type",
        fields: vec![
            FieldSpec {
                key: "name",
                label: "Name",
                hint: "Short name.",
                kind: FieldKind::Text,
            },
            FieldSpec {
                key: "titles",
                label: "Job titles",
                hint: "Titles wanted.",
                kind: FieldKind::List,
            },
            FieldSpec {
                key: "remote_only",
                label: "Only remote",
                hint: "Remote only.",
                kind: FieldKind::Bool,
            },
            FieldSpec {
                key: "min_pay",
                label: "Lowest pay",
                hint: "Dollars a year.",
                kind: FieldKind::Money,
            },
            FieldSpec {
                key: "level",
                label: "Level",
                hint: "Seniority.",
                kind: FieldKind::Choice(vec!["any", "senior"]),
            },
        ],
    }
}

fn map(v: Value) -> Map<String, Value> {
    v.as_object().unwrap().clone()
}

#[test]
fn schema_compiles_to_a_grammar_and_accepts_a_good_answer() {
    let schema = form().schema();
    assert!(json_schema_to_gbnf(&schema).unwrap().contains("root ::="));
    let ok = json!({"reply": "Done.", "changes": {
        "name": "PM", "titles": ["product manager"], "remote_only": null, "min_pay": 120000, "level": null}});
    validate(&schema, &ok).unwrap();
    let bad = json!({"reply": "Done.", "changes": {"name": 5}});
    assert!(validate(&schema, &bad).is_err());
}

#[test]
fn apply_sets_cleans_and_marks_only_real_changes() {
    let cur = map(json!({"name": "PM", "titles": ["a"]}));
    let ch = map(json!({
        "name": "PM", "titles": [" Product  Manager ", "product manager", "", "Analyst"],
        "remote_only": true, "min_pay": 120, "level": "SENIOR"}));
    let (v, changed, notes) = apply(&form(), &cur, &ch);
    assert_eq!(v["titles"], json!(["Product Manager", "Analyst"]));
    assert_eq!(v["remote_only"], json!(true));
    // Under $1,000 is not a yearly pay, so it counts as none and is no change.
    assert_eq!(v["min_pay"], json!(0));
    assert_eq!(v["level"], json!("senior"));
    assert_eq!(changed, vec!["titles", "remote_only", "level"]);
    assert!(notes.is_empty());
}

#[test]
fn apply_skips_null_unknown_and_unfit_values() {
    let cur = map(json!({"name": "Keep"}));
    let ch = map(json!({"name": null, "mystery": 1, "level": "wizard", "titles": "not a list"}));
    let (v, changed, notes) = apply(&form(), &cur, &ch);
    assert_eq!(v["name"], json!("Keep"));
    assert!(changed.is_empty());
    assert_eq!(notes.len(), 2);
    assert!(!v.contains_key("mystery"));
}

#[test]
fn prompt_carries_the_form_as_it_stands_and_the_talk() {
    let cur = form().complete(&map(json!({"name": "Typed by hand"})));
    let hist = vec![
        Turn {
            from_person: true,
            text: "add product jobs".into(),
        },
        Turn {
            from_person: false,
            text: "Added.".into(),
        },
    ];
    let p = form().prompt(&cur, &hist, "make it remote");
    assert!(p.contains("Now: \"Typed by hand\""));
    assert!(p.contains("Person: add product jobs"));
    assert!(p.contains("CeeVee: Added."));
    assert!(p.trim_end().ends_with("Person: make it remote\nAnswer:"));
}

#[tokio::test]
async fn fill_returns_the_whole_form_and_what_changed() {
    let answer = r#"{"reply":"I added product manager and made it remote only.","changes":{"name":null,"titles":["product manager"],"remote_only":true,"min_pay":null,"level":null}}"#;
    let (w, prompts) = worker(&[answer]);
    let cur = map(json!({"name": "Product jobs"}));
    let t = fill(&w, &form(), &cur, &[], "product manager, remote only")
        .await
        .unwrap();
    assert_eq!(t.values["name"], json!("Product jobs"));
    assert_eq!(t.values["titles"], json!(["product manager"]));
    assert_eq!(t.changed, vec!["titles", "remote_only"]);
    assert!(t.reply.starts_with("I added"));
    assert!(prompts.lock().unwrap()[0].contains("Product jobs"));
}

#[tokio::test]
async fn fill_retries_once_on_a_bad_answer_and_rejects_an_empty_message() {
    let good = r#"{"reply":"Ok.","changes":{"name":"X","titles":null,"remote_only":null,"min_pay":null,"level":null}}"#;
    let (w, prompts) = worker(&["nope", good]);
    let t = fill(&w, &form(), &Map::new(), &[], "call it X")
        .await
        .unwrap();
    assert_eq!(t.values["name"], json!("X"));
    assert!(prompts.lock().unwrap()[1].contains("previous answer was rejected"));
    assert!(fill(&w, &form(), &Map::new(), &[], "  ").await.is_err());
}
