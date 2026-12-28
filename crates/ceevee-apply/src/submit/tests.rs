use super::*;
use crate::check::{Checklist, Item};
use crate::engine::{FormField, Input};

#[derive(Default)]
struct Page {
    url: String,
    before: String,
    after: String,
    has_button: bool,
    pressed: bool,
}

impl BrowserDriver for Page {
    async fn goto(&mut self, _url: &str) -> Result<()> {
        Ok(())
    }
    async fn current_url(&mut self) -> Result<String> {
        Ok(self.url.clone())
    }
    async fn page_text(&mut self) -> Result<String> {
        Ok(if self.pressed {
            &self.after
        } else {
            &self.before
        }
        .clone())
    }
    async fn fields(&mut self) -> Result<Vec<FormField>> {
        Ok(vec![FormField {
            id: "a".into(),
            label: "Email".into(),
            input: Input::Text,
            required: true,
        }])
    }
    async fn fill(&mut self, _id: &str, _value: &str) -> Result<bool> {
        Ok(true)
    }
    async fn upload(&mut self, _id: &str, _path: &str) -> Result<()> {
        Ok(())
    }
    async fn click_submit(&mut self) -> Result<bool> {
        self.pressed = self.has_button;
        Ok(self.has_button)
    }
}

fn page(has_button: bool, after: &str) -> Page {
    Page {
        url: "https://apply.indeed.com/form/1".into(),
        before: "Review your application".into(),
        after: after.into(),
        has_button,
        pressed: false,
    }
}

#[tokio::test]
async fn presses_submit_and_reads_the_confirmation() {
    let mut p = page(true, "Thank you for applying!");
    assert_eq!(
        submit_application(&mut p).await.unwrap(),
        Outcome::Submitted
    );
    assert!(p.pressed);
}

#[tokio::test]
async fn a_page_that_does_not_confirm_is_reported_not_assumed() {
    let mut p = page(true, "Something went wrong");
    assert_eq!(
        submit_application(&mut p).await.unwrap(),
        Outcome::Unconfirmed
    );
}

#[tokio::test]
async fn no_final_button_hands_the_window_to_the_person() {
    let mut p = page(false, "");
    assert!(matches!(
        submit_application(&mut p).await.unwrap(),
        Outcome::NeedsYou(w) if w.contains("more steps")
    ));
}

#[tokio::test]
async fn sign_in_and_captcha_pages_are_never_pressed() {
    let mut p = page(true, "Thank you for applying");
    p.before = "Sign in. Enter your password".into();
    assert!(matches!(
        submit_application(&mut p).await.unwrap(),
        Outcome::NeedsYou(w) if w.contains("sign in")
    ));
    assert!(!p.pressed);
    let mut p = page(true, "");
    p.before = "Please verify you are human".into();
    assert!(matches!(
        submit_application(&mut p).await.unwrap(),
        Outcome::NeedsYou(_)
    ));
    assert!(!p.pressed);
    // A page that already confirms is not pressed again.
    let mut p = page(true, "");
    p.before = "Application submitted".into();
    assert_eq!(
        submit_application(&mut p).await.unwrap(),
        Outcome::Submitted
    );
    assert!(!p.pressed);
}

#[test]
fn only_final_buttons_count() {
    assert!(is_final_submit("Submit your application"));
    assert!(is_final_submit(" Submit "));
    assert!(!is_final_submit("Apply now"));
    assert!(!is_final_submit("Continue"));
}

fn item(state: State) -> Item {
    Item {
        label: "x".into(),
        state,
        detail: String::new(),
    }
}

#[test]
fn auto_submit_needs_a_complete_form_with_nothing_to_double_check() {
    let ok = Checklist {
        items: vec![item(State::Filled), item(State::LeftBlank)],
        ready_to_submit: true,
    };
    assert!(auto_submit_ok(&ok, &[]).is_ok());
    let why = auto_submit_ok(&ok, &["Kubernetes".into(), "40".into()]).unwrap_err();
    assert!(why.contains("Kubernetes, 40"), "{why}");
    let missing = Checklist {
        items: vec![item(State::NeedsYou)],
        ready_to_submit: false,
    };
    assert!(auto_submit_ok(&missing, &[]).is_err());
    let sensitive = Checklist {
        items: vec![item(State::CheckThis)],
        ready_to_submit: true,
    };
    assert!(auto_submit_ok(&sensitive, &[]).is_err());
}
