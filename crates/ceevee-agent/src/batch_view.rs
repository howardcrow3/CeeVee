//! The batch as the person sees it: each job by name, what would be sent, and what it waits for.

use ceevee_core::Result;
use ceevee_db::Db;
use ceevee_docs::store::DocKind;
use ceevee_search::{companies, postings};
use serde::Serialize;
use specta::Type;

use crate::apply_prep::documents;
use crate::batch::{self, Author, Item, State};

/// The whole batch, with the person's limits.
#[derive(Debug, Clone, Serialize, Type)]
pub struct BatchView {
    pub items: Vec<BatchLine>,
    pub paused: bool,
    /// Why approved ones wait: `day_full`, `company_wait`, or empty.
    pub waiting: String,
    pub per_day: u32,
    /// Days before another application to the same company.
    pub company_days: u32,
}

/// One job in the batch.
#[derive(Debug, Clone, Serialize, Type)]
pub struct BatchLine {
    pub id: u32,
    pub job_id: u32,
    pub title: String,
    pub company: String,
    pub url: String,
    /// `queued`, `checking`, `review`, `approved`, `sending`, `sent`, `needs_you` or `failed`.
    pub state: String,
    /// Why it stopped, or something to read before approving. Empty when there is nothing to say.
    pub note: String,
    /// CeeVee pressed Submit, or may have, so the employer may already have this one.
    pub maybe_sent: bool,
    pub questions: Vec<BatchQuestion>,
    pub documents: Vec<BatchDocument>,
}

/// A question on the form with the answer that would be given.
#[derive(Debug, Clone, Serialize, Type)]
pub struct BatchQuestion {
    pub label: String,
    pub required: bool,
    /// The choices, when the form takes only one of them.
    pub options: Vec<String>,
    /// More than one can be picked; the answer has one a line.
    pub several: bool,
    /// It asks the person to agree to something, so CeeVee leaves it to them.
    pub agreement: bool,
    pub answer: String,
    /// Things a drafted answer says that the profile does not.
    pub unsupported: Vec<String>,
    /// CeeVee wrote this answer and nobody has changed it.
    pub drafted: bool,
}

/// A resume or cover letter that would be attached.
#[derive(Debug, Clone, Serialize, Type)]
pub struct BatchDocument {
    pub id: u32,
    pub title: String,
    pub cover_letter: bool,
    /// The letter's words. Empty for a resume.
    pub text: String,
}

fn small(n: i64) -> u32 {
    u32::try_from(n).unwrap_or_default()
}

pub async fn view(db: &Db) -> Result<BatchView> {
    let mut items = Vec::new();
    for i in batch::list(db).await? {
        items.push(line(db, i).await?);
    }
    let limits = batch::limits(db).await?;
    Ok(BatchView {
        items,
        paused: batch::paused(db).await?,
        waiting: String::new(),
        per_day: small(limits.per_day),
        company_days: small(limits.company_days),
    })
}

async fn line(db: &Db, item: Item) -> Result<BatchLine> {
    let posting = postings::get(db, item.posting_id).await?;
    let company = match posting.company_id {
        Some(c) => companies::get(db, c).await?.name,
        None => String::new(),
    };
    let mut attached = Vec::new();
    // Before the form is read there is nothing to show, and afterwards the documents are history.
    if matches!(item.state, State::Review | State::Approved) {
        let d = documents(db, item.posting_id).await?;
        for (doc, cur) in [d.resume, d.cover_letter].into_iter().flatten() {
            let letter = doc.kind == DocKind::CoverLetter;
            attached.push(BatchDocument {
                id: small(doc.id),
                title: doc.title,
                cover_letter: letter,
                text: if letter { cur.content } else { String::new() },
            });
        }
    }
    let questions = item.questions.into_iter().map(|q| BatchQuestion {
        drafted: q.author == Author::Drafted,
        label: q.label,
        required: q.required,
        options: q.options,
        several: q.several,
        agreement: q.agreement,
        answer: q.answer,
        unsupported: q.unsupported,
    });
    Ok(BatchLine {
        id: small(item.id),
        job_id: small(item.posting_id),
        title: posting.title,
        company,
        url: posting.url,
        state: item.state.as_str().into(),
        note: item.note.unwrap_or_default(),
        maybe_sent: item.attempted_at.is_some() && item.state != State::Sent,
        questions: questions.collect(),
        documents: attached,
    })
}

#[cfg(test)]
mod tests;
