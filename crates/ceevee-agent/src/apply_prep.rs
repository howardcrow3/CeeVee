//! Everything the form filler needs before the browser opens: the posting's address, the person's
//! answers, and a PDF of their resume. Kept apart from the browser so it is tested without one.

use std::path::Path;

use ceevee_apply::engine::Answers;
use ceevee_apply::{greenhouse_form, job_key};
use ceevee_core::{Error, Result};
use ceevee_db::Db;
use ceevee_docs::export::{file_stem, pdf_for};
use ceevee_docs::fact_guard::{self, Flag};
use ceevee_docs::render::Paper;
use ceevee_docs::store::{self, DocKind};
use ceevee_profile::repo;
use ceevee_search::{companies, postings};
use serde_json::Value;

/// How a draft that nobody has edited yet is marked in the document store.
const DRAFTED: &str = "drafted";

/// What to open and what to put in it.
pub struct Inputs {
    pub url: String,
    pub company_and_title: String,
    pub answers: Answers,
    /// The resume used, so the person can see which one was attached.
    pub resume_title: Option<String>,
    /// The cover letter attached, if one was saved for this job.
    pub cover_letter_title: Option<String>,
    /// For the application record: the posting, its application if there is one, and the exact
    /// document versions that were attached.
    pub posting_id: i64,
    pub application_id: Option<i64>,
    pub resume_version_id: Option<i64>,
    pub cover_letter_version_id: Option<i64>,
    /// Things an AI draft that nobody has edited says and the profile does not, such as a number or
    /// a name. While there are any, the application is not sent without the person.
    pub unsupported: Vec<String>,
}

/// Gather the inputs for applying to a posting. The resume PDF is written into `pdf_dir`.
/// The resume and cover letter saved for this posting's application are used. Without them the newest
/// base resume is used and no cover letter is attached: a resume tailored for another job is never sent.
pub async fn gather(db: &Db, posting_id: i64, pdf_dir: &Path, paper: Paper) -> Result<Inputs> {
    let posting = postings::get(db, posting_id).await?;
    let mut answers = answers_from_profile(db).await?;
    if let Some(c) = posting.company_id {
        answers.applying_to = companies::get(db, c)
            .await
            .map(|c| c.name)
            .unwrap_or_default();
    }

    let application =
        ceevee_search::tracking::list(db, &ceevee_search::tracking::Filter::default())
            .await?
            .into_iter()
            .find(|a| a.posting_id == Some(posting_id))
            .map(|a| a.id);

    let mut unsupported: Vec<Flag> = Vec::new();
    let mut resume_title = None;
    let mut resume_version_id = None;
    let mut candidates = Vec::new();
    if let Some(app) = application {
        candidates.push((DocKind::TailoredResume, Some(app)));
    }
    candidates.push((DocKind::BaseResume, None));
    for (kind, app) in candidates {
        if let Some(doc) = store::list(db, Some(kind), app).await?.into_iter().next() {
            let cur = store::current(db, doc.id).await?;
            let bytes = pdf_for(doc.kind, &cur.content, paper)?;
            std::fs::create_dir_all(pdf_dir)?;
            let path = pdf_dir.join(format!("{}.pdf", file_stem(&doc.title)));
            std::fs::write(&path, bytes)?;
            answers.resume_pdf = Some(path.display().to_string());
            resume_title = Some(doc.title);
            resume_version_id = Some(cur.id);
            if kind == DocKind::TailoredResume && cur.cause == DRAFTED {
                unsupported.extend(check_resume(db, &cur.content, &posting).await?);
            }
            break;
        }
    }
    let mut cover_letter_title = None;
    let mut cover_letter_version_id = None;
    if let Some(app) = application {
        if let Some(doc) = store::list(db, Some(DocKind::CoverLetter), Some(app))
            .await?
            .into_iter()
            .next()
        {
            let cur = store::current(db, doc.id).await?;
            let bytes = pdf_for(doc.kind, &cur.content, paper)?;
            std::fs::create_dir_all(pdf_dir)?;
            let path = pdf_dir.join(format!("{}.pdf", file_stem(&doc.title)));
            std::fs::write(&path, bytes)?;
            answers.cover_letter_pdf = Some(path.display().to_string());
            cover_letter_title = Some(doc.title);
            cover_letter_version_id = Some(cur.id);
            if cur.cause == DRAFTED {
                let own = repo::profile_text(db).await?;
                let job = posting_text(db, &posting).await;
                unsupported.extend(fact_guard::check(&cur.content, &[&own, &job]));
            }
        }
    }
    unsupported.sort();
    unsupported.dedup_by(|a, b| a.text.eq_ignore_ascii_case(&b.text));
    let url = match posting.company_id {
        Some(c) => companies::get(db, c)
            .await
            .ok()
            .filter(|c| c.ats.as_deref() == Some("greenhouse"))
            .and_then(|c| greenhouse_form(&posting.url, c.board_token.as_deref()?)),
        None => None,
    };
    Ok(Inputs {
        url: url.unwrap_or(posting.url),
        company_and_title: posting.title,
        answers,
        resume_title,
        cover_letter_title,
        posting_id,
        application_id: application,
        resume_version_id,
        cover_letter_version_id,
        unsupported: unsupported.into_iter().map(|f| f.text).collect(),
    })
}

/// The posting as the drafting model saw it: title, company, place and text.
pub(crate) async fn posting_text(db: &Db, p: &postings::Posting) -> String {
    let company = match p.company_id {
        Some(c) => companies::get(db, c).await.ok().map(|c| c.name),
        None => None,
    };
    [
        Some(p.title.clone()),
        company,
        p.location.clone(),
        p.body.clone(),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join("\n")
}

/// The same check the draft had when it was written: numbers must be in the person's own base
/// resume, names in it or in the posting.
async fn check_resume(db: &Db, content: &str, posting: &postings::Posting) -> Result<Vec<Flag>> {
    let Some(base) = store::list(db, Some(DocKind::BaseResume), None)
        .await?
        .into_iter()
        .next()
    else {
        return Ok(Vec::new());
    };
    let base = store::current(db, base.id).await?;
    let (Ok(base), Ok(draft)) = (
        serde_json::from_str::<Value>(&base.content),
        serde_json::from_str::<Value>(content),
    ) else {
        return Ok(Vec::new());
    };
    let own = fact_guard::text_of(&base);
    let job = posting_text(db, posting).await;
    Ok(fact_guard::check_value_split(
        &draft,
        &[&own, &job],
        &[&own],
    ))
}

/// The resume that would be attached for this posting, as its title and content: the one saved
/// for the posting's application, else the newest base resume.
pub async fn resume_for(db: &Db, posting_id: i64) -> Result<Option<(String, String)>> {
    let application =
        ceevee_search::tracking::list(db, &ceevee_search::tracking::Filter::default())
            .await?
            .into_iter()
            .find(|a| a.posting_id == Some(posting_id))
            .map(|a| a.id);
    let mut candidates = Vec::new();
    if let Some(app) = application {
        candidates.push((DocKind::TailoredResume, Some(app)));
    }
    candidates.push((DocKind::BaseResume, None));
    for (kind, app) in candidates {
        if let Some(doc) = store::list(db, Some(kind), app).await?.into_iter().next() {
            let cur = store::current(db, doc.id).await?;
            return Ok(Some((doc.title, cur.content)));
        }
    }
    Ok(None)
}

/// The answers the person's profile gives: name, contact details, links and the answers they
/// saved on purpose for sensitive questions.
async fn answers_from_profile(db: &Db) -> Result<Answers> {
    let basics = repo::get_basics(db).await?;
    if basics.full_name.trim().is_empty() {
        return Err(Error::Invalid(
            "Add your name to your profile before applying.".into(),
        ));
    }
    let links = repo::get_links(db).await?;
    let facts = ceevee_profile::answers::for_forms(&repo::list_facts(db).await?);
    let jobs = repo::list_entries(db, repo::EntryKind::Experience).await?;
    let mut answers = Answers::from_parts(
        &basics.full_name,
        basics.email.as_deref(),
        basics.phone.as_deref(),
        basics.location.as_deref(),
        &links,
        &facts,
    );
    // The job the person still holds, when it is clear which one that is.
    let ongoing = |e: &&repo::Entry| e.end_date.as_deref().unwrap_or("").trim().is_empty();
    let mut now = jobs.iter().filter(ongoing);
    if let (Some(job), None) = (now.next(), now.next()) {
        answers.current_title = job.title.clone();
        answers.current_company = job.organization.clone().unwrap_or_default();
    }
    answers.employers = jobs.into_iter().filter_map(|e| e.organization).collect();
    Ok(answers)
}

/// The saved job a page is for, whichever of the job's addresses it is.
pub async fn posting_for_page(db: &Db, url: &str) -> Result<Option<i64>> {
    let Some(key) = job_key(url) else {
        return Ok(None);
    };
    let all = postings::links(db).await?;
    let found = all
        .into_iter()
        .find(|(_, u)| job_key(u) == Some(key.clone()));
    Ok(found.map(|(id, _)| id))
}

/// Answers for a page that is not one of the saved jobs, such as one the person found in their
/// own browser: the profile and the newest base resume as a PDF in `pdf_dir`.
pub async fn gather_general(db: &Db, pdf_dir: &Path, paper: Paper) -> Result<Answers> {
    let mut answers = answers_from_profile(db).await?;
    if let Some(doc) = store::list(db, Some(DocKind::BaseResume), None)
        .await?
        .into_iter()
        .next()
    {
        let cur = store::current(db, doc.id).await?;
        let bytes = pdf_for(doc.kind, &cur.content, paper)?;
        std::fs::create_dir_all(pdf_dir)?;
        let path = pdf_dir.join(format!("{}.pdf", file_stem(&doc.title)));
        std::fs::write(&path, bytes)?;
        answers.resume_pdf = Some(path.display().to_string());
    }
    Ok(answers)
}

#[cfg(test)]
mod tests;
