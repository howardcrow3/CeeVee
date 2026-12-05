//! Guardrails for automation: pages it must never visit and controls that mean "submit".

use url::Url;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    LinkedInMessaging,
    LinkedInEasyApply,
    IndeedApply,
    ZipRecruiterOneClick,
    AccountCreation,
    Captcha,
    NotWebAddress,
}

impl Refusal {
    pub fn reason(self) -> &'static str {
        match self {
            Self::LinkedInMessaging => "CeeVee never automates LinkedIn messaging",
            Self::LinkedInEasyApply => "CeeVee never automates LinkedIn Easy Apply",
            Self::IndeedApply => "CeeVee never automates Indeed Apply",
            Self::ZipRecruiterOneClick => "CeeVee never automates ZipRecruiter 1-Click",
            Self::AccountCreation => "creating accounts is left to you",
            Self::Captcha => "CAPTCHA pages are left to you",
            Self::NotWebAddress => "only web addresses (http or https) can be opened",
        }
    }
}

fn host_is(host: &str, domain: &str) -> bool {
    host == domain || host.ends_with(&format!(".{domain}"))
}

/// `Err` when automation must not go to this page. `page_text` is optional visible text, used to
/// spot CAPTCHA and sign-up pages.
pub fn check_navigation(url: &str, page_text: Option<&str>) -> Result<(), Refusal> {
    // Posting addresses come from job feeds and emails, so they are not trusted: anything that is
    // not a plain web address (file:, javascript:, chrome:, or text that is not an address) is out.
    match Url::parse(url) {
        Ok(u) if matches!(u.scheme(), "http" | "https") && u.host_str().is_some() => {}
        _ => return Err(Refusal::NotWebAddress),
    }
    if let Ok(u) = Url::parse(url) {
        let host = u.host_str().unwrap_or("").to_ascii_lowercase();
        let path = u.path().to_ascii_lowercase();
        if host_is(&host, "linkedin.com") {
            if path.starts_with("/messaging") {
                return Err(Refusal::LinkedInMessaging);
            }
            if path.contains("/apply") || u.query().is_some_and(|q| q.contains("openSDUIApplyFlow"))
            {
                return Err(Refusal::LinkedInEasyApply);
            }
        }
        if host_is(&host, "indeed.com") && (path.contains("/apply") || host.starts_with("apply.")) {
            return Err(Refusal::IndeedApply);
        }
        if host_is(&host, "ziprecruiter.com") && path.contains("1-click") {
            return Err(Refusal::ZipRecruiterOneClick);
        }
        // Whole path segments, so a job called `registered-nurse` is not mistaken for a sign-up.
        let signup = path
            .split('/')
            .any(|seg| matches!(seg, "signup" | "sign-up" | "register" | "registration"));
        if signup || path.contains("create-account") {
            return Err(Refusal::AccountCreation);
        }
    }
    if let Some(t) = page_text {
        let t = t.to_ascii_lowercase();
        // A challenge the person is asked to pass. The bare word "captcha" is not enough: many
        // real forms carry a "protected by reCAPTCHA" footer and no challenge at all.
        let t = t.replace('\u{2019}', "'");
        if [
            "verify you are human",
            "verify you're human",
            "i'm not a robot",
            "i am not a robot",
            "complete the captcha",
            "solve the captcha",
            "complete the security check",
            "select all images",
            "select all squares",
        ]
        .iter()
        .any(|p| t.contains(p))
        {
            return Err(Refusal::Captcha);
        }
    }
    Ok(())
}

/// True when clicking a control with this text submits an application.
pub fn is_submit_control(text: &str) -> bool {
    let t = text.trim().to_ascii_lowercase();
    [
        "submit application",
        "submit",
        "apply now",
        "send application",
        "finish application",
    ]
    .iter()
    .any(|p| t == *p || t.starts_with(&format!("{p} ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recaptcha_footer_is_not_a_challenge() {
        let footer = "Apply for this job. This site is protected by reCAPTCHA and the Google Privacy Policy applies.";
        assert_eq!(
            check_navigation("https://boards.greenhouse.io/acme/jobs/1", Some(footer)),
            Ok(())
        );
        for t in [
            "Please complete the CAPTCHA to continue",
            "I\u{2019}m not a robot",
            "Select all images with traffic lights",
        ] {
            assert_eq!(
                check_navigation("https://jobs.acme.com/apply", Some(t)),
                Err(Refusal::Captcha),
                "{t}"
            );
        }
    }

    #[test]
    fn job_titles_that_start_like_a_signup_page_are_not_refused() {
        for url in [
            "https://jobs.acme.com/jobs/registered-nurse/123",
            "https://jobs.acme.com/careers/registrar",
            "https://jobs.acme.com/signups-team-lead",
        ] {
            assert_eq!(check_navigation(url, None), Ok(()), "{url}");
        }
        for url in [
            "https://jobs.acme.com/register",
            "https://jobs.acme.com/en/Sign-Up/",
            "https://jobs.acme.com/candidate/registration?x=1",
        ] {
            assert_eq!(
                check_navigation(url, None),
                Err(Refusal::AccountCreation),
                "{url}"
            );
        }
    }

    #[test]
    fn never_list_pages_are_refused() {
        assert_eq!(
            check_navigation("https://www.linkedin.com/messaging/thread/1", None),
            Err(Refusal::LinkedInMessaging)
        );
        assert_eq!(
            check_navigation("https://www.linkedin.com/jobs/view/1/apply", None),
            Err(Refusal::LinkedInEasyApply)
        );
        assert_eq!(
            check_navigation("https://apply.indeed.com/x", None),
            Err(Refusal::IndeedApply)
        );
        assert_eq!(
            check_navigation("https://www.ziprecruiter.com/apply/1-click/9", None),
            Err(Refusal::ZipRecruiterOneClick)
        );
        assert_eq!(
            check_navigation("https://jobs.acme.com/signup", None),
            Err(Refusal::AccountCreation)
        );
        assert_eq!(
            check_navigation(
                "https://jobs.acme.com/apply",
                Some("Please verify you are human")
            ),
            Err(Refusal::Captcha)
        );
    }

    #[test]
    fn only_web_addresses_are_opened() {
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "chrome://settings",
            "about:blank",
            "not a url",
            "",
        ] {
            assert_eq!(
                check_navigation(bad, None),
                Err(Refusal::NotWebAddress),
                "{bad}"
            );
        }
        assert_eq!(check_navigation("HTTP://jobs.acme.com/1", None), Ok(()));
    }

    #[test]
    fn ordinary_pages_pass() {
        assert_eq!(
            check_navigation(
                "https://boards.greenhouse.io/acme/jobs/1",
                Some("Apply for this job")
            ),
            Ok(())
        );
        assert_eq!(
            check_navigation("https://www.linkedin.com/jobs/view/1", None),
            Ok(())
        );
    }

    #[test]
    fn submit_detection() {
        assert!(is_submit_control("Submit Application"));
        assert!(is_submit_control(" Submit "));
        assert!(is_submit_control("Apply now"));
        assert!(!is_submit_control("Next"));
        assert!(!is_submit_control("Save draft"));
        assert!(!is_submit_control("Attach resume"));
    }
}
