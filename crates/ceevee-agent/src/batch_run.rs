//! The two things done in a browser for each application in the batch: reading its form, and sending
//! it once it is approved. See [`crate::batch`] for the order and the rules.

use std::path::Path;

use ceevee_ai::ModelWorker;
use ceevee_apply::check::State as Line;
use ceevee_apply::engine::{
    fill_application, is_application, questions, read_form, Asked, BrowserDriver,
};
use ceevee_apply::submit::{looks_like_sign_in, submit_application, unsupported_note, Outcome};
use ceevee_apply::{classify_field, detect, FieldKind};
use ceevee_core::Result;
use ceevee_db::Db;
use ceevee_docs::draft::draft_answer;
use ceevee_docs::render::Paper;
use ceevee_profile::repo;
use ceevee_search::{postings, record, tracking};
use serde_json::{json, Value};

use crate::apply_prep::{gather, posting_text, Inputs};
use crate::batch::{Author, Checked, End, Item, Question};

/// A statement this short, such as "I agree", does not say what to.
const BARE: usize = 3;
/// A label this long says what ticking the box means.
const SENTENCE: usize = 9;

/// Reading a form did not lead to something the person can approve.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub why: String,
    /// Trying again later may help, such as when the internet was off.
    pub again: bool,
    /// The page did not show the form. A browser the person is signed in with may see it.
    pub no_form: bool,
}

fn stop(why: impl Into<String>) -> Problem {
    Problem {
        why: why.into(),
        again: false,
        no_form: false,
    }
}

/// Read the form for a job and prepare what the person will be shown. Nothing is typed or sent.
/// Without a `worker` the written questions are left for the person.
pub async fn check_one<D: BrowserDriver>(
    db: &Db,
    driver: &mut D,
    worker: Option<&ModelWorker>,
    item: &Item,
    dir: &Path,
) -> std::result::Result<Checked, Problem> {
    let inputs = gather(db, item.posting_id, dir, Paper::UsLetter)
        .await
        .map_err(|e| stop(e.to_string()))?;
    if inputs.answers.resume_pdf.is_none() {
        return Err(stop("Add a resume in Documents first."));
    }
    let (_, fields) = read_form(driver, &inputs.url).await.map_err(|e| Problem {
        // A page CeeVee must not touch stays that way.
        again: !matches!(e, ceevee_core::Error::Invalid(_)),
        why: e.to_string(),
        no_form: false,
    })?;
    if !is_application(&fields) {
        let text = driver.page_text().await.unwrap_or_default();
        let why = if looks_like_sign_in(&text) {
            "The site wants you to sign in first."
        } else {
            "CeeVee could not find the form. The job may be closed, or it may use a site CeeVee cannot fill in yet."
        };
        return Err(Problem {
            no_form: true,
            ..stop(why)
        });
    }
    let asked = questions(&fields, &inputs.answers);
    // A few words beside a box are one of several answers, with nothing to say to what. A whole sentence
    // is a statement the person can read and tick.
    let boxes = |q: &&Asked| {
        let words = q.label.split_whitespace().count();
        q.required && !q.agreement && q.options == ["yes"] && words < SENTENCE
    };
    if let Some(q) = asked.iter().find(boxes) {
        return Err(stop(format!(
            "The form has tick boxes CeeVee cannot answer yet, such as \"{}\".",
            q.label
        )));
    }
    // "Acknowledge" and nothing more: the person would agree to words they have not seen.
    let bare = |q: &&Asked| {
        let words = q.label.split_whitespace().count();
        q.agreement && (words == 0 || q.options == ["yes"] && words <= BARE)
    };
    if let Some(q) = asked.iter().find(bare) {
        return Err(stop(format!(
            "The form asks you to agree to something CeeVee could not read, next to \"{}\".",
            q.label
        )));
    }
    if let Some(q) = asked
        .iter()
        .find(|q| q.required && q.answer.is_none() && is_upload(&q.label, &fields))
    {
        return Err(stop(format!(
            "The form asks for a document: \"{}\".",
            q.label
        )));
    }
    let mut out = Vec::new();
    for q in asked {
        if q.answer.is_none() && !q.required && is_upload(&q.label, &fields) {
            continue;
        }
        out.push(answered(db, worker, item, q).await);
    }
    Ok(Checked {
        questions: out,
        note: unsupported_note(&inputs.unsupported),
        resume_version_id: inputs.resume_version_id,
        cover_letter_version_id: inputs.cover_letter_version_id,
    })
}

/// Take in edits the person made to the resume or cover letter while this one waited for them, so that
/// approving it approves the documents as they are now.
pub async fn refresh_documents(db: &Db, item: &Item, dir: &Path) -> Result<()> {
    let i = gather(db, item.posting_id, dir, Paper::UsLetter).await?;
    let now = (i.resume_version_id, i.cover_letter_version_id);
    if now == (item.resume_version_id, item.cover_letter_version_id) {
        return Ok(());
    }
    let note = unsupported_note(&i.unsupported);
    crate::batch::set_documents(db, item.id, now.0, now.1, note.as_deref()).await
}

fn is_upload(label: &str, fields: &[ceevee_apply::engine::FormField]) -> bool {
    let file = ceevee_apply::engine::Input::File;
    fields.iter().any(|f| f.label == label && f.input == file)
}

/// The question with the person's saved answer, or a draft when it asks for a written one.
async fn answered(db: &Db, worker: Option<&ModelWorker>, item: &Item, q: Asked) -> Question {
    let mut out = Question {
        required: q.required,
        options: q.options,
        several: q.several,
        agreement: q.agreement,
        answer: q.answer.clone().unwrap_or_default(),
        author: Author::Saved,
        unsupported: Vec::new(),
        label: q.label,
    };
    let write = q.answer.is_none()
        && q.required
        && q.long
        && !q.agreement
        && classify_field(&out.label) == FieldKind::Unknown;
    if let (true, Some(w)) = (write, worker) {
        match draft(db, w, item, &out.label).await {
            Ok(Some(d)) => {
                out.unsupported = d.flags.into_iter().map(|f| f.text).collect();
                out.answer = d.content;
                out.author = Author::Drafted;
            }
            Ok(None) => {}
            // The person can still write it.
            Err(e) => tracing::warn!("could not draft an answer: {e}"),
        }
    }
    out
}

async fn draft(
    db: &Db,
    worker: &ModelWorker,
    item: &Item,
    question: &str,
) -> Result<Option<ceevee_docs::draft::Draft>> {
    let own = repo::profile_text(db).await?;
    let posting = postings::get(db, item.posting_id).await?;
    let job = posting_text(db, &posting).await;
    draft_answer(worker, &own, &job, question).await
}

/// Fill in and send one approved application, with exactly what the person approved.
pub async fn send_one<D: BrowserDriver>(db: &Db, driver: &mut D, item: &Item, dir: &Path) -> End {
    let mut inputs = match gather(db, item.posting_id, dir, Paper::UsLetter).await {
        Ok(i) => i,
        Err(e) => return End::Stopped(e.to_string()),
    };
    if (inputs.resume_version_id, inputs.cover_letter_version_id)
        != (item.resume_version_id, item.cover_letter_version_id)
    {
        return End::Stopped(
            "Your resume or cover letter for this job changed after you approved it. Press Try again, then check it once more.".into(),
        );
    }
    inputs.answers.approved = Some(
        item.questions
            .iter()
            .map(|q| (q.label.clone(), q.answer.clone()))
            .collect(),
    );
    let report = match fill_application(driver, &inputs.url, &inputs.answers).await {
        Ok(r) => r,
        Err(e) => return End::Stopped(format!("The form could not be filled in: {e}")),
    };
    let list = report.checklist();
    if let Some(i) = list.items.iter().find(|i| i.state == Line::NeedsYou) {
        return End::Stopped(format!("\"{}\": {}.", i.label, i.detail));
    }
    let end = match submit_application(driver).await {
        Ok(Outcome::Submitted) => End::Sent,
        Ok(Outcome::Unconfirmed) => End::Unsure(
            "CeeVee pressed Submit, but the site did not say the application went through. Check your email before applying again.".into(),
        ),
        Ok(Outcome::HeldUp(why)) => End::Unsure(format!("CeeVee pressed Submit, but {why}.")),
        Ok(Outcome::NeedsYou(why)) => End::Stopped(format!("Not sent: {why}.")),
        // The button may have been pressed before this went wrong.
        Err(e) => End::Unsure(format!("CeeVee could not tell if this was sent: {e}")),
    };
    if end == End::Sent {
        if let Err(e) = keep_record(db, item, &inputs, &report).await {
            tracing::warn!("could not save the application record: {e}");
        }
    }
    end
}

/// Note what was sent, and move the application to Sent.
async fn keep_record(
    db: &Db,
    item: &Item,
    inputs: &Inputs,
    report: &ceevee_apply::engine::FillReport,
) -> Result<()> {
    let now = ceevee_search::sources::now_iso();
    let application = match inputs.application_id {
        Some(id) => id,
        None => {
            let new = tracking::NewApplication {
                posting_id: Some(item.posting_id),
                company_id: postings::get(db, item.posting_id).await?.company_id,
                category_id: None,
            };
            tracking::create(db, &new, &now).await?.id
        }
    };
    let filled: Vec<Value> = report
        .filled
        .iter()
        .map(|f| json!({"label": f.label, "value": f.value, "review": f.review}))
        .collect();
    record::save(
        db,
        &record::NewRecord {
            posting_id: item.posting_id,
            application_id: Some(application),
            event: record::Event::Submitted,
            url: report.url.clone(),
            ats: Some(detect(&report.url).as_str().to_string()),
            resume_version_id: inputs.resume_version_id,
            cover_letter_version_id: inputs.cover_letter_version_id,
            filled: Value::Array(filled),
            skipped: json!([]),
        },
    )
    .await?;
    let (sent, by) = (tracking::Status::Sent, tracking::Cause::Agent);
    tracking::set_status(db, application, sent, by, &now).await?;
    Ok(())
}

#[cfg(test)]
mod tests;
