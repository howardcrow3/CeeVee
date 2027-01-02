//! Submitting an application: the one step that sends it. It runs only when the person approved it
//! (or chose Auto for submitting), and only on a form that is complete.
//!
//! CeeVee stops and hands the window back to the person when anything looks wrong: a required answer
//! is missing, a sign-in page or CAPTCHA is in the way, there is no final submit button (a form with
//! more steps), or the page does not say the application went through.

use ceevee_core::{Error, Result};

use crate::check::{Checklist, State};
use crate::engine::BrowserDriver;
use crate::guard::check_navigation;

/// How a submit attempt ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The page says the application was received.
    Submitted,
    /// The button was pressed but the page did not confirm. The person should look.
    Unconfirmed,
    /// CeeVee did not (or could not) submit; the person finishes in the window. Says why.
    NeedsYou(String),
    /// The button was pressed and something still stands in the way. The employer may or may not have
    /// it, so it must not simply be sent again.
    HeldUp(String),
}

/// Whether a filled form may be submitted without a person reading it first. A required field
/// that needs the person, a sensitive or salary answer worth a look, or a resume or letter that says
/// something the profile does not (`unsupported`) blocks it.
pub fn auto_submit_ok(c: &Checklist, unsupported: &[String]) -> std::result::Result<(), String> {
    if !c.ready_to_submit {
        return Err("a required answer is missing".into());
    }
    if c.items.iter().any(|i| i.state == State::CheckThis) {
        return Err("it has a sensitive or salary answer you should read first".into());
    }
    if let Some(note) = unsupported_note(unsupported) {
        return Err(note);
    }
    Ok(())
}

/// What to tell the person about things in the attached documents their profile does not back up.
pub fn unsupported_note(unsupported: &[String]) -> Option<String> {
    let shown: Vec<&str> = unsupported.iter().take(5).map(String::as_str).collect();
    (!shown.is_empty()).then(|| {
        format!(
            "the resume or cover letter mentions {}, which your profile does not",
            shown.join(", ")
        )
    })
}

/// Final submit buttons only. "Apply now" is left out on purpose: on a posting it opens the form
/// instead of sending anything.
pub fn is_final_submit(text: &str) -> bool {
    let t = text.trim().to_ascii_lowercase();
    [
        "submit application",
        "submit your application",
        "submit",
        "send application",
        "finish application",
    ]
    .iter()
    .any(|p| t == *p || t.starts_with(&format!("{p} ")))
}

/// Whether the page says an application went through.
pub fn is_confirmation(text: &str) -> bool {
    let t = text.to_ascii_lowercase().replace('\u{2019}', "'");
    [
        "application submitted",
        "application has been submitted",
        "your application was sent",
        "application sent",
        "application has been received",
        "we've received your application",
        "we have received your application",
        "thank you for applying",
        "thanks for applying",
        "successfully applied",
        "you've applied",
        "you have applied",
    ]
    .iter()
    .any(|p| t.contains(p))
}

/// A sign-in page is in the way: the person signs in themselves, then asks again.
pub fn looks_like_sign_in(text: &str) -> bool {
    let t = text.to_ascii_lowercase();
    t.contains("password") && (t.contains("sign in") || t.contains("log in"))
}

fn needs(why: &str) -> Result<Outcome> {
    Ok(Outcome::NeedsYou(why.to_string()))
}

/// Press the final submit button on the page the driver is showing.
pub async fn submit_application<D: BrowserDriver>(driver: &mut D) -> Result<Outcome> {
    let url = driver.current_url().await?;
    let text = driver.page_text().await?;
    if check_navigation(&url, Some(&text)).is_err() {
        return needs("a CAPTCHA or a page CeeVee does not touch is in the way");
    }
    if is_confirmation(&text) {
        return Ok(Outcome::Submitted);
    }
    if looks_like_sign_in(&text) {
        return needs("the site wants you to sign in first. Sign in in the window, then ask again");
    }
    let pressed = driver
        .click_submit()
        .await
        .map_err(|e| Error::Other(format!("could not press submit: {e}")))?;
    if !pressed {
        return needs("there is no final submit button on this page; the form may have more steps");
    }
    let after = driver.page_text().await?;
    let url = driver.current_url().await?;
    if check_navigation(&url, Some(&after)).is_err() {
        let why = "a CAPTCHA appeared after pressing submit";
        return Ok(Outcome::HeldUp(why.into()));
    }
    Ok(if is_confirmation(&after) {
        Outcome::Submitted
    } else {
        Outcome::Unconfirmed
    })
}

#[cfg(test)]
mod tests;
