//! The boxes that ask the person to agree to something.
//!
//! Only two everyday ones are ever ticked, and only when the person said so on their Profile: having
//! read the employer's privacy notice, and the answers being true. Everything else is a promise only the
//! person can make: arbitration, text messages, background checks, or that no AI helped, which is not
//! true of a letter CeeVee drafted. A statement that mentions any of those is left for them, whatever
//! else it says.

use crate::choice::{declines, has, negated, words};
use crate::engine::{Answers, Input};

/// The saved answers, by the id of their Profile question.
pub const PRIVACY: &str = "agree_privacy";
pub const ACCURATE: &str = "agree_accurate";
pub const ACCEPT: &str = "Accept it for me";

/// Words that make a statement more than a privacy notice or a promise that the answers are true.
const MORE: &[&str] = &[
    "ai",
    "artificial",
    "generative",
    "own work",
    "my own",
    "your own",
    "assistance",
    "arbitrat",
    "dispute",
    "waive",
    "release",
    "liab",
    "terms",
    "text messag",
    "sms",
    "whatsapp",
    "phone",
    "marketing",
    "newsletter",
    "talent",
    "future",
    "other opportunit",
    "other role",
    "background",
    "credit",
    "fraud",
    "drug",
    "screening",
    "authoriz",
    "authoris",
    "sponsor",
    "investigat",
    "record",
    "transcri",
    "interview",
    "confidential",
    "compet",
    "proprietary",
    "salary",
    "compensation",
    "relocat",
    "office",
    "onsite",
    "at will",
    "demographic",
    "biometric",
    "sell",
];

/// What a field that asks for agreement should get.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Agreement {
    /// The person said to accept these: the choice to pick, or "yes" for a box to tick.
    Accept(String),
    /// Theirs to read and accept.
    Theirs,
}

fn agrees(option: &str) -> bool {
    let w = words(option);
    let t = w.join(" ");
    let says = [
        "agree",
        "acknowledge",
        "acknowledged",
        "accept",
        "accepted",
        "confirm",
        "confirmed",
        "consent",
        "certify",
        "understand",
        "have read",
        "have reviewed",
    ];
    !negated(&t) && !has(&t, "opt out") && says.iter().any(|s| has(&t, s))
}

/// The choice that agrees, when there is one and every other choice refuses.
fn accepting(options: &[String], statement: &str) -> Option<String> {
    let real: Vec<&String> = options.iter().filter(|o| !words(o).is_empty()).collect();
    let yes = |o: &str| words(o) == ["yes"];
    let mut found = real
        .iter()
        .filter(|o| agrees(o) || (yes(o) && agrees(statement)));
    let first = found.next()?;
    let others_refuse = real
        .iter()
        .filter(|o| *o != first)
        .all(|o| declines(o) || negated(&words(o).join(" ")));
    (found.next().is_none() && others_refuse).then(|| first.to_string())
}

/// Whether this field asks the person to agree to something, and what to do about it.
pub(crate) fn agreement(label: &str, input: &Input, answers: &Answers) -> Option<Agreement> {
    let (accept, said) = match input {
        Input::Select(options) => (
            accepting(options, label)?,
            format!("{label} {}", options.join(" ")),
        ),
        Input::Checkbox if agrees(label) => ("yes".to_string(), label.to_string()),
        _ => return None,
    };
    let text = format!(" {} ", words(&said).join(" "));
    // From the start of a word; the shortest only as a whole word.
    let mentions = |p: &&str| {
        if p.len() <= 3 {
            has(text.trim(), p)
        } else {
            text.contains(&format!(" {p}"))
        }
    };
    let privacy = text.contains(" privacy ") || text.contains(" data protection ");
    let accurate = [
        " accurate ",
        " true and correct ",
        " true and complete ",
        " true complete ",
        " complete and correct ",
    ]
    .iter()
    .any(|p| text.contains(p));
    let allowed = |key: &str| answers.saved.get(key).is_some_and(|v| v == ACCEPT);
    let ok = (privacy || accurate)
        && !MORE.iter().any(mentions)
        && (!privacy || allowed(PRIVACY))
        && (!accurate || allowed(ACCURATE));
    Some(if ok {
        Agreement::Accept(accept)
    } else {
        Agreement::Theirs
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(keys: &[&str]) -> Answers {
        let mut a = Answers::default();
        for k in keys {
            a.saved.insert(k.to_string(), ACCEPT.into());
        }
        a
    }

    fn list(options: &[&str]) -> Input {
        Input::Select(options.iter().map(|o| o.to_string()).collect())
    }

    const NOTICE: &str = "I acknowledge that I have read Acme's Candidate Privacy Notice.";

    #[test]
    fn a_privacy_notice_is_accepted_only_when_the_person_said_so() {
        let one = list(&["Yes"]);
        let get = |a: &Answers| agreement(NOTICE, &one, a);
        assert_eq!(
            get(&said(&[PRIVACY])),
            Some(Agreement::Accept("Yes".into()))
        );
        assert_eq!(get(&said(&[ACCURATE])), Some(Agreement::Theirs));
        assert_eq!(get(&said(&[])), Some(Agreement::Theirs));
        let tick = agreement(NOTICE, &Input::Checkbox, &said(&[PRIVACY]));
        assert_eq!(tick, Some(Agreement::Accept("yes".into())));
    }

    #[test]
    fn true_answers_are_confirmed_only_when_the_person_said_so() {
        let q = "I confirm all answers provided by me are true and correct.";
        let o = list(&["I acknowledge", "I do not agree"]);
        let yes = Some(Agreement::Accept("I acknowledge".into()));
        assert_eq!(agreement(q, &o, &said(&[ACCURATE])), yes);
        assert_eq!(agreement(q, &o, &said(&[PRIVACY])), Some(Agreement::Theirs));
    }

    #[test]
    fn a_promise_about_anything_else_is_left_for_the_person() {
        let a = said(&[PRIVACY, ACCURATE]);
        for q in [
            "Please confirm receipt of the Privacy Notice and US Arbitration Agreement.",
            "I confirm that my application is accurate and written without AI tools.",
            "I affirm that all information is accurate and reflects my own work.",
            "By my phone number I agree to receive text messages under the privacy policy.",
            "I agree to a background check under the privacy policy.",
            "The answers I give about work authorization are accurate.",
            "Agreement to Arbitrate",
            "Our expectations for interviews",
        ] {
            let got = agreement(q, &list(&["I agree"]), &a);
            assert_eq!(got, Some(Agreement::Theirs), "{q}");
        }
    }

    #[test]
    fn a_real_choice_is_never_taken_for_an_agreement() {
        let a = said(&[PRIVACY, ACCURATE]);
        let two = list(&["I consent to one privacy notice", "I consent to another"]);
        assert_eq!(agreement("Privacy", &two, &a), None);
        let yes_no = list(&["Yes", "No"]);
        assert_eq!(agreement("Are you an accurate typist?", &yes_no, &a), None);
        assert_eq!(agreement("LinkedIn", &Input::Checkbox, &a), None);
    }
}
