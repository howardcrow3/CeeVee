//! Checks on what the model wrote for a guide. Nothing that claims to come from the employer or
//! from the person's history is shown unless the words are really there.

use ceevee_docs::fact_guard;
use serde_json::Value;

use super::{Ask, Fact, Question, Source, Stage, Step, Story, WrittenGuide, WrittenProcess};

/// Steps nobody wrote about. More than this would be a made-up process.
const MOST_GUESSES: usize = 2;
const ASKS_EACH: usize = 3;

/// Names that are a sender or a job, not a person: "Talent", "Hiring Team", "Founder".
const NOT_A_PERSON: [&str; 17] = [
    "team",
    "talent",
    "recruiting",
    "recruitment",
    "recruiter",
    "careers",
    "hiring",
    "hr",
    "people",
    "human",
    "founder",
    "ceo",
    "cto",
    "manager",
    "director",
    "interviewer",
    "panel",
];
/// Words that show a "step" is only the emails about it, or the whole process in one.
const NOT_A_STEP: [&str; 13] = [
    "confirm",
    "confirmed",
    "confirmation",
    "schedule",
    "scheduled",
    "scheduling",
    "book",
    "booked",
    "booking",
    "invitation",
    "invite",
    "receive",
    "process",
];

/// One of `words` is in `text`.
pub(super) fn any_word(text: &str, words: &[&str]) -> bool {
    plain(text).split(' ').any(|w| words.contains(&w))
}

/// Lower case words with one space between them, to compare text whatever its punctuation.
pub fn plain(s: &str) -> String {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(" ")
}

/// `part` appears in `whole` as whole words.
pub(super) fn has(whole: &str, part: &str) -> bool {
    let part = plain(part);
    !part.is_empty() && format!(" {} ", plain(whole)).contains(&format!(" {part} "))
}

/// Without list numbers and dashes in front.
fn tidy(s: &str) -> String {
    s.trim()
        .trim_start_matches(|c: char| c.is_ascii_digit() || ".)-• ".contains(c))
        .trim()
        .to_string()
}

/// Advice written as if the person said it. It tends to claim things they never told CeeVee.
fn speaks_for_them(text: &str) -> bool {
    any_word(text, &["i", "my", "me"])
}

/// Takes a word from the posting that the person's history does not have, such as a skill the job
/// asks for. Said in their own voice, that would claim something they never told CeeVee.
fn borrows(text: &str, history: &str, posting: &str) -> bool {
    const FINE: [&str; 12] = [
        "about",
        "candidate",
        "company",
        "experience",
        "looking",
        "position",
        "requirements",
        "skills",
        "strong",
        "their",
        "where",
        "working",
    ];
    // The first five letters, so that "report" and "reports" are the same word.
    let start = |w: &str| w.chars().take(5).collect::<String>();
    let words = |t: &str| -> Vec<String> { plain(t).split(' ').map(start).collect() };
    let (theirs, asked) = (words(history), words(posting));
    plain(text)
        .split(' ')
        .filter(|w| w.chars().count() >= 5 && !FINE.contains(w))
        .map(start)
        .any(|w| asked.contains(&w) && !theirs.contains(&w))
}

/// Something said about the person: names may come from the posting, but a number must be theirs.
fn about_them(text: &str, history: &str, posting: &str) -> bool {
    // The first word is capitalized because it comes first, not because it is a name.
    let mut letters = text.chars();
    let text = match (letters.next(), letters.next()) {
        (Some(a), Some(b)) if b.is_lowercase() => {
            format!("{}{b}{}", a.to_lowercase(), letters.as_str())
        }
        _ => text.to_string(),
    };
    let text = Value::String(text);
    fact_guard::check_value_split(&text, &[history, posting], &[history]).is_empty()
}

pub(super) struct Checked {
    pub opening: String,
    pub stories: Vec<Story>,
    pub questions: Vec<Question>,
}

/// `list` is the numbered facts the model chose from, `history` the whole profile.
pub(super) fn guide(w: WrittenGuide, list: &[Fact], history: &str, posting: &str) -> Checked {
    let fact = |n: i64| {
        usize::try_from(n)
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|n| list.get(n))
    };
    let mut stories: Vec<Story> = Vec::new();
    for s in w.stories {
        let Some(f) = fact(s.fact) else { continue };
        if stories.iter().any(|t| t.fact == *f) {
            continue;
        }
        let ok = |text: &str| {
            !text.is_empty() && !speaks_for_them(text) && about_them(text, history, posting)
        };
        let (title, tell) = (tidy(&s.title), s.tell.trim().to_string());
        stories.push(Story {
            title: if ok(&title) { title } else { first_words(f) },
            tell: if ok(&tell) { tell } else { String::new() },
            fact: f.clone(),
        });
    }
    let (sound, doubtful): (Vec<_>, Vec<_>) = w
        .questions
        .into_iter()
        .map(|q| Question {
            question: tidy(&q.question),
            why: if speaks_for_them(&q.why) {
                String::new()
            } else {
                q.why.trim().to_string()
            },
            fact: fact(q.fact).cloned(),
        })
        .filter(|q| !q.question.is_empty())
        .partition(|q| fact_guard::check(&q.question, &[history, posting]).is_empty());
    // One that names something neither side mentions is used only when there is little else.
    let enough = 3usize.saturating_sub(sound.len());
    let questions = sound
        .into_iter()
        .chain(doubtful.into_iter().take(enough))
        .collect();
    let opening = w.opening.trim().to_string();
    Checked {
        // With no work history the model makes something up, so there is no opening.
        opening: if !list.is_empty()
            && about_them(&opening, history, posting)
            && !borrows(&opening, history, posting)
        {
            opening
        } else {
            String::new()
        },
        stories,
        questions,
    }
}

fn first_words(f: &Fact) -> String {
    let words: Vec<&str> = f.text.split_whitespace().take(5).collect();
    words
        .join(" ")
        .trim_end_matches([',', '.', ';', ':'])
        .to_string()
}

/// The questions someone already answered, then new ones, without repeats. At least one new one is
/// offered however many were answered.
pub(super) fn together(kept: Vec<Question>, new: Vec<Question>, usual: usize) -> Vec<Question> {
    let most = usual.max(kept.len() + 1);
    let mut out: Vec<Question> = Vec::new();
    for q in kept.into_iter().chain(new) {
        if out.len() < most && !out.iter().any(|o| plain(&o.question) == plain(&q.question)) {
            out.push(q);
        }
    }
    out
}

/// Where the process may have been read.
pub(super) struct Texts<'a> {
    pub emails: &'a str,
    pub posting: &'a str,
    pub website: &'a str,
}

pub(super) struct Process {
    pub steps: Vec<Step>,
    /// Name and role.
    pub people: Vec<(String, String)>,
    pub format: String,
}

/// `not_them` are names that can never be an interviewer: the person and the company.
pub(super) fn process(
    w: WrittenProcess,
    texts: &Texts,
    not_them: &[&str],
    applied: bool,
) -> Process {
    let all = [texts.emails, texts.posting, texts.website];
    let said = |text: &str| fact_guard::check(text, &all).is_empty();
    let mut guesses = 0;
    let mut steps: Vec<Step> = Vec::new();
    for mut s in w.steps {
        s.name = tidy(&s.name);
        s.detail = s.detail.trim().to_string();
        if s.name.is_empty()
            || any_word(&s.name, &NOT_A_STEP)
            || steps.iter().any(|o| plain(&o.name) == plain(&s.name))
        {
            continue;
        }
        s.source = read_in(&s, texts);
        if s.source == Source::Guess {
            s.quote.clear();
            guesses += 1;
            // A guess that states a name or a number is an invention.
            if guesses > MOST_GUESSES || !said(&s.name) {
                continue;
            }
        }
        // The employer's own sentence, copied, reads as if the person said it.
        if !said(&s.detail) || speaks_for_them(&s.detail) {
            s.detail.clear();
        }
        if has(&s.name, "phone") && !all.iter().any(|t| has(t, "phone") || has(t, "call")) {
            s.name = "Interview".into();
        }
        steps.push(s);
    }
    if steps.is_empty() {
        steps = usual_steps(applied);
    }
    put_in_order(&mut steps);
    let mut people: Vec<(String, String)> = Vec::new();
    for p in w.interviewers {
        let name = p.name.split_whitespace().collect::<Vec<_>>().join(" ");
        let looks_like_a_name = (1..=5).contains(&name.split(' ').count())
            && !name.contains(|c: char| c.is_ascii_digit() || "@/:".contains(c));
        if !looks_like_a_name
            || !has(texts.emails, &name)
            || any_word(&name, &NOT_A_PERSON)
            || not_them.iter().any(|n| plain(n) == plain(&name))
            || people.iter().any(|(n, _)| plain(n) == plain(&name))
        {
            continue;
        }
        let role = p.role.trim();
        let role = if has(texts.emails, role) { role } else { "" };
        people.push((name, role.to_string()));
    }
    // How it is held must be in their emails word for word, or it was only a likely guess.
    let format = w.format.trim();
    let in_emails = |w: &str| {
        has(texts.emails, w)
            || has(texts.emails, w.trim_end_matches('s'))
            || has(texts.emails, &format!("{w}s"))
            || ["a", "at", "in", "for", "and"].contains(&w)
    };
    let written = plain(format).split(' ').all(in_emails);
    Process {
        steps,
        people,
        format: if written { format } else { "" }.to_string(),
    }
}

/// Where the quoted words really are, looking first where the model said. A guess when nowhere.
fn read_in(s: &Step, t: &Texts) -> Source {
    if s.source == Source::Guess || s.quote.split_whitespace().count() < 2 {
        return Source::Guess;
    }
    let places = [
        (Source::Email, t.emails),
        (Source::Posting, t.posting),
        (Source::Website, t.website),
    ];
    let found = |p: &&(Source, &str)| has(p.1, &s.quote);
    places
        .iter()
        .filter(|p| p.0 == s.source)
        .find(found)
        .or_else(|| places.iter().find(found))
        .map_or(Source::Guess, |p| p.0)
}

/// What to show when nobody says anything about the process.
fn usual_steps(applied: bool) -> Vec<Step> {
    let step = |name: &str, stage| Step {
        name: name.into(),
        detail: String::new(),
        stage,
        source: Source::Guess,
        quote: String::new(),
    };
    let mut out = vec![
        step("Interview", Stage::Next),
        step("Decision", Stage::Later),
    ];
    if applied {
        out.insert(0, step("You applied", Stage::Done));
    }
    out
}

/// Done steps come first, then exactly one next, then the rest.
fn put_in_order(steps: &mut [Step]) {
    let last = steps.len().saturating_sub(1);
    let next = steps
        .iter()
        .position(|s| s.stage != Stage::Done)
        .unwrap_or(last);
    for (n, s) in steps.iter_mut().enumerate() {
        s.stage = match n.cmp(&next) {
            std::cmp::Ordering::Less => Stage::Done,
            std::cmp::Ordering::Equal => Stage::Next,
            std::cmp::Ordering::Greater => Stage::Later,
        };
    }
}

/// Questions for the interviewers. One for a name that is not on the list fits nobody, so it goes.
pub(super) fn asks(written: Vec<Ask>, names: &[&str], sources: &[&str]) -> Vec<Ask> {
    let mut out: Vec<Ask> = Vec::new();
    for a in written {
        let person = match plain(&a.person).as_str() {
            "" => String::new(),
            key => match names.iter().find(|n| plain(n) == key) {
                Some(n) => (*n).to_string(),
                // With nobody known the model may write "nobody", so the question is for anyone.
                None if names.is_empty() => String::new(),
                None => continue,
            },
        };
        let question = tidy(&a.question);
        if question.is_empty()
            || out.iter().any(|o| plain(&o.question) == plain(&question))
            || out.iter().filter(|o| o.person == person).count() >= ASKS_EACH
            || !fact_guard::check(&question, sources).is_empty()
            || tests_the_person(&question, &a.why)
        {
            continue;
        }
        out.push(Ask {
            person,
            question,
            why: a.why.trim().to_string(),
        });
    }
    // Nobody the person will meet is left without a question.
    for (n, name) in names.iter().enumerate() {
        if !out.iter().any(|a| a.person == *name) {
            let (question, why) = SOMEONE[n % SOMEONE.len()];
            out.push(Ask {
                person: (*name).to_string(),
                question: question.into(),
                why: why.into(),
            });
        }
    }
    if !out.iter().any(|a| a.person.is_empty()) {
        for (question, why) in ANYONE {
            out.push(Ask {
                person: String::new(),
                question: question.into(),
                why: why.into(),
            });
        }
    }
    out
}

/// A question the wrong way round: one an interviewer asks, not the person being interviewed.
fn tests_the_person(question: &str, why: &str) -> bool {
    const SIGNS: [&str; 7] = [
        "describe a time",
        "tell me about a time",
        "your strengths",
        "would you take",
        "would you handle",
        "how do you stay",
        "why do you want",
    ];
    has(why, "candidate") || has(question, "candidate") || SIGNS.iter().any(|s| has(question, s))
}

/// Good questions for one interviewer, for when none were written.
const SOMEONE: [(&str, &str); 4] = [
    (
        "What would you most want help with from the person you hire?",
        "Tells you what matters to them.",
    ),
    (
        "How would we work together day to day?",
        "Tells you what the job is like with them.",
    ),
    (
        "What made you join, and what keeps you here?",
        "Tells you what they value about the place.",
    ),
    (
        "What has changed most on your team this past year?",
        "Tells you where things are going.",
    ),
];

/// Good questions for any interview, for when none were written.
const ANYONE: [(&str, &str); 2] = [
    (
        "What would a good first six months in this job look like?",
        "Tells you what they will judge you on.",
    ),
    (
        "What do you find hardest about working here?",
        "An honest answer says more than the posting does.",
    ),
];
