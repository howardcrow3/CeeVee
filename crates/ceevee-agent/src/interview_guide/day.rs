//! One page for the day of the interview: the few things worth having beside you. The screen and
//! the PDF show the same page.

use ceevee_docs::day as print;
use serde::Serialize;
use specta::Type;

use super::{Ask, GuideView};

const STORIES: usize = 3;
const NEWS: usize = 2;
const ANSWER_CHARS: usize = 160;
const ASKS_EACH: usize = 2;

/// One line: the main words, and a smaller note after them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct DayLine {
    pub main: String,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Type)]
pub struct DaySection {
    pub title: String,
    pub lines: Vec<DayLine>,
}

/// The page, from what is in the guide now. Sections with nothing in them are left out.
pub fn sections(g: &GuideView) -> Vec<DaySection> {
    let line = |main: &str, note: &str| DayLine {
        main: main.trim().to_string(),
        note: note.trim().to_string(),
    };
    let asks = |list: &[Ask]| -> Vec<DayLine> {
        let some = list.iter().take(ASKS_EACH);
        some.map(|a| line(&a.question, "")).collect()
    };
    let mut out = vec![
        DaySection {
            title: format!("About {}", g.company),
            lines: match g.about.summary.as_str() {
                "" => Vec::new(),
                s => vec![line(s, "")],
            },
        },
        DaySection {
            title: "News to bring up".into(),
            lines: g
                .news
                .items
                .iter()
                .take(NEWS)
                .map(|n| line(&n.story.headline, &n.say))
                .collect(),
        },
        DaySection {
            title: "Who you will meet".into(),
            lines: g.people.iter().map(|p| line(&p.name, &p.role)).collect(),
        },
        DaySection {
            title: "Say this early".into(),
            lines: match g.opening.as_str() {
                "" => Vec::new(),
                o => vec![line(o, "")],
            },
        },
        DaySection {
            title: "Stories to tell".into(),
            lines: g
                .stories
                .iter()
                .take(STORIES)
                .map(|s| line(&s.title, &format!("{} ({})", s.fact.text, s.fact.job)))
                .collect(),
        },
        DaySection {
            title: "Likely questions".into(),
            lines: g
                .questions
                .iter()
                .map(|q| line(&q.question, &start_of(&q.answer)))
                .collect(),
        },
    ];
    for p in &g.people {
        out.push(DaySection {
            title: format!("Ask {}", p.name),
            lines: asks(&p.asks),
        });
    }
    out.push(DaySection {
        title: "Ask anyone".into(),
        lines: asks(&g.asks),
    });
    out.retain(|s| !s.lines.is_empty());
    out
}

/// The start of a kept answer, enough to jog the memory.
fn start_of(answer: &str) -> String {
    let flat = answer.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= ANSWER_CHARS {
        return flat;
    }
    let cut: String = flat.chars().take(ANSWER_CHARS).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a);
    format!("{cut}…")
}

/// The page for printing.
pub fn sheet(g: &GuideView) -> print::Sheet {
    let title = match g.company.as_str() {
        "" => g.title.clone(),
        c => format!("{c}: {}", g.title),
    };
    let day = chrono::NaiveDateTime::parse_from_str(&g.interview_at, "%Y-%m-%dT%H:%M");
    let when = day.map(|d| d.format("%A, %B %-d at %H:%M").to_string());
    let when: Vec<String> = [when.unwrap_or_default(), g.format.clone()]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect();
    let line = |l: DayLine| print::Line {
        main: l.main,
        note: l.note,
    };
    print::Sheet {
        title,
        when: when.join(". "),
        sections: g
            .day
            .iter()
            .cloned()
            .map(|s| print::Section {
                title: s.title,
                lines: s.lines.into_iter().map(line).collect(),
            })
            .collect(),
    }
}
