//! The Profile page's view of the profile: contact details, work history, education, skills and
//! links as one object, saved back as a whole. Every resume and cover letter is built from it. The
//! tables are the ones [`crate::repo`] owns.

use ceevee_core::Error;
use ceevee_db::Db;
use serde::{Deserialize, Serialize};
use specta::Type;
use sqlx::Row;

use crate::repo::{Basics, Entry, EntryKind};

/// One job or school on the Profile page. Empty text means "not given".
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct ProfileEntryView {
    pub title: String,
    pub organization: String,
    pub location: String,
    pub start_date: String,
    pub end_date: String,
    pub bullets: Vec<String>,
}

/// Everything on the Profile page.
#[derive(Debug, Clone, Default, Serialize, Deserialize, Type)]
pub struct ProfileView {
    pub full_name: String,
    pub headline: String,
    pub email: String,
    pub phone: String,
    pub location: String,
    pub summary: String,
    pub links: Vec<String>,
    pub experience: Vec<ProfileEntryView>,
    pub education: Vec<ProfileEntryView>,
    pub skills: Vec<String>,
}

/// A document that is built from part of the profile.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ProfileUsedBy {
    pub id: u32,
    pub title: String,
    /// `base_resume`, `resume_variant`, `tailored_resume` or `cover_letter`.
    pub kind: String,
}

/// One part of the profile and the documents that use it.
#[derive(Debug, Clone, Serialize, Type)]
pub struct ProfileUse {
    /// `contact`, `headline`, `summary`, `links`, `experience`, `education` or `skills`.
    pub section: String,
    pub documents: Vec<ProfileUsedBy>,
}

fn opt(s: &str) -> Option<String> {
    let t = s.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

fn entry_view(e: Entry) -> ProfileEntryView {
    ProfileEntryView {
        title: e.title,
        organization: e.organization.unwrap_or_default(),
        location: e.location.unwrap_or_default(),
        start_date: e.start_date.unwrap_or_default(),
        end_date: e.end_date.unwrap_or_default(),
        bullets: e.bullets,
    }
}

fn entry_from_view(kind: EntryKind, v: &ProfileEntryView) -> Entry {
    Entry {
        id: None,
        kind,
        title: v.title.trim().to_owned(),
        organization: opt(&v.organization),
        location: opt(&v.location),
        start_date: opt(&v.start_date),
        end_date: opt(&v.end_date),
        bullets: v.bullets.clone(),
    }
}

/// The profile as one object: the same data the resume screens and the chat read.
pub async fn load(db: &Db) -> Result<ProfileView, String> {
    let e = |e: Error| e.to_string();
    let b = crate::repo::get_basics(db).await.map_err(e)?;
    Ok(ProfileView {
        full_name: b.full_name,
        headline: b.headline.unwrap_or_default(),
        email: b.email.unwrap_or_default(),
        phone: b.phone.unwrap_or_default(),
        location: b.location.unwrap_or_default(),
        summary: b.summary.unwrap_or_default(),
        links: crate::repo::get_links(db).await.map_err(e)?,
        experience: crate::repo::list_entries(db, EntryKind::Experience)
            .await
            .map_err(e)?
            .into_iter()
            .map(entry_view)
            .collect(),
        education: crate::repo::list_entries(db, EntryKind::Education)
            .await
            .map_err(e)?
            .into_iter()
            .map(entry_view)
            .collect(),
        skills: crate::repo::list_skills(db).await.map_err(e)?,
    })
}

/// Write the whole page back.
pub async fn store(db: &Db, v: &ProfileView) -> Result<(), String> {
    let e = |e: Error| e.to_string();
    crate::repo::set_basics(
        db,
        &Basics {
            full_name: v.full_name.trim().to_owned(),
            headline: opt(&v.headline),
            email: opt(&v.email),
            phone: opt(&v.phone),
            location: opt(&v.location),
            summary: opt(&v.summary),
        },
    )
    .await
    .map_err(e)?;
    crate::repo::set_links(db, &v.links).await.map_err(e)?;
    let jobs: Vec<Entry> = v
        .experience
        .iter()
        .map(|x| entry_from_view(EntryKind::Experience, x))
        .collect();
    crate::repo::replace_entries(db, EntryKind::Experience, &jobs)
        .await
        .map_err(e)?;
    let schools: Vec<Entry> = v
        .education
        .iter()
        .map(|x| entry_from_view(EntryKind::Education, x))
        .collect();
    crate::repo::replace_entries(db, EntryKind::Education, &schools)
        .await
        .map_err(e)?;
    crate::repo::set_skills(db, &v.skills).await.map_err(e)
}

/// For each part of the profile, the resumes and letters that use it. A resume uses a part when it
/// has something under it; a cover letter is written from the whole profile.
pub async fn usage(db: &Db) -> Result<Vec<ProfileUse>, String> {
    const ALL: [&str; 7] = [
        "contact",
        "headline",
        "summary",
        "links",
        "experience",
        "education",
        "skills",
    ];
    let rows = sqlx::query(
        "SELECT d.id, d.kind, d.title, v.content FROM document d \
         LEFT JOIN document_version v ON v.id = d.current_version_id \
         WHERE d.kind IN ('base_resume','resume_variant','tailored_resume','cover_letter') ORDER BY d.id DESC",
    )
    .fetch_all(db.pool())
    .await
    .map_err(|e| e.to_string())?;
    let mut out: Vec<ProfileUse> = ALL
        .iter()
        .map(|s| ProfileUse {
            section: (*s).to_owned(),
            documents: Vec::new(),
        })
        .collect();
    for r in rows {
        let kind: String = r.get("kind");
        let content: Option<String> = r.get("content");
        let sections: Vec<&str> = if kind == "cover_letter" {
            ALL.to_vec()
        } else {
            crate::resume_json::used_sections(&content.unwrap_or_default())
        };
        for u in &mut out {
            if sections.contains(&u.section.as_str()) {
                u.documents.push(ProfileUsedBy {
                    id: r.get::<i64, _>("id") as u32,
                    title: r.get("title"),
                    kind: kind.clone(),
                });
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_page_round_trips_and_resumes_report_what_they_use() {
        let db = Db::open_in_memory().await.unwrap();
        let v = ProfileView {
            full_name: "Maria Lopez".into(),
            headline: "Analyst".into(),
            links: vec!["https://linkedin.com/in/m".into()],
            experience: vec![ProfileEntryView {
                title: "Senior Analyst".into(),
                organization: "Northfield".into(),
                bullets: vec!["Built dashboards".into()],
                ..Default::default()
            }],
            skills: vec!["SQL".into()],
            ..Default::default()
        };
        store(&db, &v).await.unwrap();
        let back = load(&db).await.unwrap();
        assert_eq!(back.headline, "Analyst");
        assert_eq!(back.experience[0].organization, "Northfield");
        assert_eq!(back.skills, ["SQL"]);
        let resume = crate::resume_json::profile_resume(&db).await.unwrap();
        ceevee_docs::store::create(
            &db,
            ceevee_docs::store::DocKind::BaseResume,
            "Base resume",
            None,
            None,
            &resume.to_string(),
            "test",
        )
        .await
        .unwrap();
        ceevee_docs::store::create(
            &db,
            ceevee_docs::store::DocKind::CoverLetter,
            "Letter",
            None,
            None,
            "Hi",
            "test",
        )
        .await
        .unwrap();
        let u = usage(&db).await.unwrap();
        let of = |s: &str| u.iter().find(|x| x.section == s).unwrap().documents.len();
        assert_eq!((of("experience"), of("skills"), of("headline")), (2, 2, 2));
        assert_eq!(of("education"), 1, "only the letter uses education");
    }
}
