//! The profile written out as a JSON-Resume-style document, the form CeeVee stores base resumes in.

use ceevee_core::Result;
use ceevee_db::Db;
use serde_json::{json, Value};

use crate::repo::{get_basics, get_links, list_entries, list_skills, Entry, EntryKind};

fn work(e: &Entry) -> Value {
    json!({
        "name": e.organization.clone().unwrap_or_default(),
        "position": e.title,
        "startDate": e.start_date.clone().unwrap_or_default(),
        "endDate": e.end_date.clone().unwrap_or_default(),
        "highlights": e.bullets,
    })
}

fn education(e: &Entry) -> Value {
    // An education entry keeps the degree in the title and the field after a comma, if any.
    let (study, area) = e
        .title
        .split_once(',')
        .map_or((e.title.as_str(), ""), |(a, b)| (a, b.trim()));
    json!({
        "institution": e.organization.clone().unwrap_or_default(),
        "studyType": study.trim(),
        "area": area,
        "endDate": e.end_date.clone().unwrap_or_default(),
    })
}

/// The parts of the profile a saved resume (JSON text) draws on: `contact`, `headline`, `summary`,
/// `links`, `experience`, `education` and `skills`. A part counts when the resume has something
/// under it. Text that is not JSON uses none.
pub fn used_sections(resume_json: &str) -> Vec<&'static str> {
    let Ok(v) = serde_json::from_str::<Value>(resume_json) else {
        return Vec::new();
    };
    let text = |p: &str| {
        v.pointer(p)
            .and_then(Value::as_str)
            .is_some_and(|s| !s.trim().is_empty())
    };
    let list = |p: &str| {
        v.pointer(p)
            .and_then(Value::as_array)
            .is_some_and(|a| !a.is_empty())
    };
    let mut out = Vec::new();
    if text("/basics/name") || text("/basics/email") || text("/basics/phone") {
        out.push("contact");
    }
    if text("/basics/label") {
        out.push("headline");
    }
    if text("/basics/summary") {
        out.push("summary");
    }
    if list("/basics/profiles") {
        out.push("links");
    }
    if list("/work") {
        out.push("experience");
    }
    if list("/education") {
        out.push("education");
    }
    if list("/skills") {
        out.push("skills");
    }
    out
}

/// The whole profile as a resume document.
pub async fn profile_resume(db: &Db) -> Result<Value> {
    let b = get_basics(db).await?;
    let links = get_links(db).await?;
    let jobs = list_entries(db, EntryKind::Experience).await?;
    let schools = list_entries(db, EntryKind::Education).await?;
    let skills = list_skills(db).await?;
    Ok(json!({
        "basics": {
            "name": b.full_name,
            "label": b.headline.unwrap_or_default(),
            "email": b.email.unwrap_or_default(),
            "phone": b.phone.unwrap_or_default(),
            "location": b.location.unwrap_or_default(),
            "summary": b.summary.unwrap_or_default(),
            "profiles": links.iter().map(|u| json!({ "url": u })).collect::<Vec<_>>(),
        },
        "work": jobs.iter().map(work).collect::<Vec<_>>(),
        "education": schools.iter().map(education).collect::<Vec<_>>(),
        "skills": skills.iter().map(|s| json!({ "name": s })).collect::<Vec<_>>(),
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repo::{add_entry, add_skill, set_basics, Basics};

    #[tokio::test]
    async fn writes_the_profile_as_a_resume() {
        let db = Db::open_in_memory().await.unwrap();
        set_basics(
            &db,
            &Basics {
                full_name: "Maria Lopez".into(),
                email: Some("m@example.com".into()),
                ..Basics::default()
            },
        )
        .await
        .unwrap();
        add_entry(
            &db,
            &Entry {
                id: None,
                kind: EntryKind::Experience,
                title: "Senior Analyst".into(),
                organization: Some("Northfield".into()),
                location: None,
                start_date: Some("2021-03".into()),
                end_date: None,
                bullets: vec!["Built dashboards".into()],
            },
        )
        .await
        .unwrap();
        add_entry(
            &db,
            &Entry {
                id: None,
                kind: EntryKind::Education,
                title: "B.S., Industrial Engineering".into(),
                organization: Some("Ohio State".into()),
                location: None,
                start_date: None,
                end_date: Some("2018".into()),
                bullets: vec![],
            },
        )
        .await
        .unwrap();
        add_skill(&db, "SQL").await.unwrap();
        let r = profile_resume(&db).await.unwrap();
        assert_eq!(r["basics"]["name"], "Maria Lopez");
        assert_eq!(r["work"][0]["position"], "Senior Analyst");
        assert_eq!(r["work"][0]["highlights"][0], "Built dashboards");
        assert_eq!(r["education"][0]["studyType"], "B.S.");
        assert_eq!(r["education"][0]["area"], "Industrial Engineering");
        assert_eq!(r["skills"][0]["name"], "SQL");
    }

    #[test]
    fn says_which_parts_of_the_profile_a_resume_uses() {
        let r = r#"{"basics":{"name":"A","email":"","label":"Analyst"},"work":[{}],"education":[],"skills":[{"name":"SQL"}]}"#;
        assert_eq!(
            used_sections(r),
            ["contact", "headline", "experience", "skills"]
        );
        assert!(used_sections("not json").is_empty());
    }
}
