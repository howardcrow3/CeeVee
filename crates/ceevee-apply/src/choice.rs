//! Which of a form's own choices says the same as the answer a person saved.
//!
//! Every form words these its own way: "Prefer not to answer" is "I don't wish to answer" on one and
//! "Decline To Self Identify" on the next. These are answers about visas, race, disability and
//! military service, so nothing is guessed: a choice is picked only when it is the only one that
//! fits. In every other case the question is left for the person.

use crate::engine::Answers;

const NEGATIONS: [&str; 7] = ["not", "no", "non", "never", "without", "neither", "nor"];

/// Wordings of the same answer, as [`meaning`] writes them; the first stands for the rest.
const SAME: &[&[&str]] = &[
    &["man", "male"],
    &["woman", "female"],
    &["white", "caucasian", "white caucasian"],
    &["black african american", "black", "african american"],
    &["two more races", "multiracial", "multi racial"],
    &["permanent resident", "green card holder"],
    &["united states", "united states of america", "usa", "us"],
];

/// The words of a text in lower case, with short forms written out.
pub(crate) fn words(text: &str) -> Vec<String> {
    let t = text
        .to_lowercase()
        .replace('\u{2019}', "'")
        .replace("n't", " not")
        .replace("i'd", "i would")
        .replace("nonbinary", "non binary")
        .replace("alaskan", "alaska")
        .replace('.', "");
    t.split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// The text without what it says in brackets, unless that is all there is.
fn without_brackets(text: &str) -> String {
    let mut depth = 0;
    let out: String = text
        .chars()
        .filter(|c| {
            match c {
                '(' => depth += 1,
                ')' => depth -= 1,
                _ => return depth <= 0,
            }
            false
        })
        .collect();
    if out.trim().is_empty() {
        text.to_string()
    } else {
        out
    }
}

/// The words that carry the answer, joined by single spaces.
fn meaning(text: &str) -> String {
    // A list of dialing codes writes "United States+1".
    let text = match text.rsplit_once('+') {
        Some((name, code))
            if !name.trim().is_empty() && code.bytes().all(|b| b.is_ascii_digit()) =>
        {
            name
        }
        _ => text,
    };
    let mut w = words(&without_brackets(text));
    w.retain(|w| !["or", "and"].contains(&w.as_str()));
    if w.len() > 1 {
        w.retain(|w| w != "other");
    }
    let joined = w.join(" ");
    // Said next to a race on forms that ask both at once; see `pick_race`.
    let core = joined
        .strip_suffix(" not hispanic latino")
        .unwrap_or(&joined);
    SAME.iter()
        .find(|group| group.contains(&core))
        .map_or(core, |group| group[0])
        .to_string()
}

pub(crate) fn has(text: &str, phrase: &str) -> bool {
    !phrase.is_empty() && format!(" {text} ").contains(&format!(" {phrase} "))
}

pub(crate) fn negated(text: &str) -> bool {
    text.split(' ').any(|w| NEGATIONS.contains(&w))
}

/// Whether a choice is a way of not answering.
pub(crate) fn declines(text: &str) -> bool {
    let w = words(text);
    let t = w.join(" ");
    if ["decline", "declined", "not disclosed"].contains(&t.as_str()) {
        return true;
    }
    let refuses = [
        "prefer not to",
        "rather not",
        "decline to",
        "not wish to",
        "wish not to",
        "not want to",
        "choose not to",
        "not care to",
    ]
    .iter()
    .any(|p| has(&t, p));
    let telling = [
        "answer", "say", "disclose", "identify", "specify", "respond", "state", "share", "provide",
    ];
    refuses && w.iter().any(|w| telling.contains(&w.as_str()))
}

/// The only one that passes, or nothing.
fn only<'a>(options: &[&'a String], fits: impl Fn(&str) -> bool) -> Option<&'a String> {
    let mut it = options.iter().filter(|o| fits(o));
    let first = it.next()?;
    it.next().is_none().then_some(*first)
}

/// "Yes" or "no" when the text starts with it.
fn lead(text: &str) -> Option<&'static str> {
    match words(text).first().map(String::as_str) {
        Some("yes") => Some("yes"),
        Some("no") => Some("no"),
        _ => None,
    }
}

/// The choice that says the same as `value`, when exactly one does.
pub(crate) fn pick(options: &[String], value: &str) -> Option<String> {
    let v = value.trim().to_lowercase();
    if let Some(o) = options.iter().find(|o| o.trim().to_lowercase() == v) {
        return Some(o.clone());
    }
    let all: Vec<&String> = options.iter().collect();
    if declines(value) {
        return only(&all, declines).cloned();
    }
    let real: Vec<&String> = all.into_iter().filter(|o| !declines(o)).collect();
    let want = meaning(value);
    if want.is_empty() {
        return None;
    }
    if real.iter().any(|o| meaning(o) == want) {
        return only(&real, |o| meaning(o) == want).cloned();
    }
    if let Some(yes_no) = lead(value) {
        if real.iter().any(|o| lead(o).is_some()) {
            return only(&real, |o| lead(o) == Some(yes_no)).cloned();
        }
        return pick_statement(&real, &want, yes_no == "yes").cloned();
    }
    // "Boston" in "Boston, MA". Not when the choice denies something the answer does not.
    if want == "other" {
        return None;
    }
    only(&real, |o| {
        let m = meaning(o);
        has(&m, &want) && (negated(&want) || !negated(&m))
    })
    .cloned()
}

/// Where the person heard of the job. Forms name their own site in many ways ("Acme careers page");
/// when none is listed, "Other" is true of any answer.
pub(crate) fn pick_source(options: &[String], value: &str) -> Option<String> {
    let all: Vec<&String> = options.iter().collect();
    let own_site = |o: &str| {
        let t = words(o).join(" ");
        let site = has(&t, "site") || has(&t, "website") || has(&t, "page");
        site && (has(&t, "career") || has(&t, "careers") || has(&t, "company"))
    };
    let named = if value == "Company website" {
        only(&all, own_site).cloned()
    } else {
        None
    };
    named
        .or_else(|| pick(options, value))
        .or_else(|| only(&all, |o| words(o).first().is_some_and(|w| w == "other")).cloned())
}

/// Yes or no, on a form that writes the two out: "I will require it" and "I will not require it".
fn pick_statement<'a>(real: &[&'a String], want: &str, yes: bool) -> Option<&'a String> {
    // "Yes, I have a disability" where the form has "I have a disability".
    if let Some((_, rest)) = want.split_once(' ') {
        return only(real, |o| meaning(o) == rest);
    }
    let bare = |o: &str| -> String {
        let w = words(o);
        let kept: Vec<_> = w.iter().filter(|w| *w != "not" && *w != "do").collect();
        kept.into_iter().cloned().collect::<Vec<_>>().join(" ")
    };
    let is_not = |o: &str| has(&words(o).join(" "), "not");
    only(real, |o| {
        is_not(o) != yes
            && real
                .iter()
                .any(|other| is_not(other) == yes && bare(other) == bare(o))
    })
}

/// The choice for an answer the person saved, taking the question and their other answers into account.
pub(crate) fn pick_saved(
    options: &[String],
    label: &str,
    key: &str,
    value: &str,
    answers: &Answers,
) -> Option<String> {
    if declines(value) {
        return pick(options, value);
    }
    if key.contains("race") || key.contains("ethnic") {
        return pick_race(options, value, answers);
    }
    if key.contains("hispanic") || key.contains("latin") {
        return pick(options, value).or_else(|| pick_hispanic(options, lead(value)? == "yes"));
    }
    match meaning(value).as_str() {
        "i am a protected veteran" => pick_veteran(options, label, true),
        "i am not a protected veteran" => pick_veteran(options, label, false),
        _ => pick(options, value),
    }
}

fn names_hispanic(option: &str) -> bool {
    let w = words(option);
    w.iter()
        .any(|w| w.starts_with("hispanic") || w.starts_with("latin"))
}

fn pick_hispanic(options: &[String], yes: bool) -> Option<String> {
    let all: Vec<&String> = options.iter().filter(|o| !declines(o)).collect();
    only(&all, |o| {
        let t = words(o).join(" ");
        if yes {
            names_hispanic(o) && !negated(&t)
        } else {
            ["not hispanic or latino", "not hispanic latino"].contains(&t.as_str())
        }
    })
    .cloned()
}

/// Some forms ask race and Hispanic or Latino in one list, where "White" means "White, and not
/// Hispanic". There the race alone does not say which is true.
fn pick_race(options: &[String], race: &str, answers: &Answers) -> Option<String> {
    if options.iter().any(|o| names_hispanic(o)) {
        return match lead(answers.saved_for("hispanic")?)? {
            "yes" => pick_hispanic(options, true),
            _ => pick(options, race),
        };
    }
    pick(options, race)
}

/// "Not a protected veteran" is also true of someone who served, so it never becomes "not a veteran".
fn pick_veteran(options: &[String], label: &str, protected: bool) -> Option<String> {
    let real: Vec<&String> = options.iter().filter(|o| !declines(o)).collect();
    if real.iter().any(|o| lead(o).is_some()) {
        let clear = protected || label.to_lowercase().contains("protected");
        return clear
            .then(|| pick(options, if protected { "Yes" } else { "No" }))
            .flatten();
    }
    let text = |o: &str| words(o).join(" ");
    let veteran = |t: &str| has(t, "veteran") || has(t, "veterans");
    if protected {
        let is = |o: &str| !negated(&text(o)) && veteran(&text(o));
        return only(&real, |o| is(o) && has(&text(o), "protected"))
            .or_else(|| only(&real, is))
            .cloned();
    }
    let denies = only(&real, |o| negated(&text(o)))?;
    let t = text(denies);
    (t.ends_with("not a protected veteran") && t.matches("veteran").count() == 1)
        .then(|| denies.clone())
}

#[cfg(test)]
mod tests;
