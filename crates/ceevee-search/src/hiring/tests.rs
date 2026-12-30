use super::*;
use crate::sources::{FetchFuture, PageFuture};
use std::collections::HashMap;
use std::sync::Mutex;

struct Site {
    pages: HashMap<&'static str, String>,
    asked: Mutex<Vec<String>>,
}

impl Site {
    fn new(pages: &[(&'static str, String)]) -> Self {
        Self {
            pages: pages.iter().cloned().collect(),
            asked: Mutex::default(),
        }
    }
}

impl Fetcher for Site {
    fn get(&self, url: String) -> FetchFuture {
        self.asked.lock().unwrap().push(url.clone());
        let page = self.pages.get(url.as_str()).cloned();
        Box::pin(async move { page.ok_or_else(|| ceevee_core::Error::Other("404".into())) })
    }
    fn get_page(&self, url: String) -> PageFuture {
        let body = self.get(url.clone());
        Box::pin(async move { Ok((url, body.await?)) })
    }
}

fn steps() -> String {
    format!(
        "<nav>Home</nav><h1>Our hiring process</h1><p>First a call of 30 minutes. {}</p>",
        "Then you meet the team and talk about your work. ".repeat(6)
    )
}

#[tokio::test]
async fn follows_the_link_about_hiring_on_the_same_site() {
    let site = Site::new(&[
        (
            "https://acme.com/careers",
            r#"<a href="https://other.example/how-we-hire">How we hire</a>
               <a href="/team">Team</a><a class="x" href="/careers/Process">How we interview</a>"#
                .into(),
        ),
        ("https://acme.com/careers/Process", steps()),
    ]);
    let page = find(&site, &["https://acme.com/careers".into()])
        .await
        .unwrap();
    assert_eq!(page.url, "https://acme.com/careers/Process");
    assert!(page.text.starts_with("Our hiring process"));
    assert!(page.text.contains("30 minutes"));
    // The other site was never opened.
    assert_eq!(site.asked.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn reads_the_careers_page_itself_when_it_has_the_steps() {
    let site = Site::new(&[("https://acme.com/careers", steps())]);
    let page = find(&site, &["https://acme.com/careers".into()])
        .await
        .unwrap();
    assert_eq!(page.url, "https://acme.com/careers");
}

#[tokio::test]
async fn nothing_said_and_private_addresses_give_nothing() {
    let site = Site::new(&[(
        "https://acme.com/",
        r#"<a href="http://192.168.0.1/hiring-process">Hiring process</a><p>We make maps.</p>"#
            .into(),
    )]);
    let starts = ["http://localhost/careers".into(), "https://acme.com".into()];
    assert_eq!(find(&site, &starts).await, None);
    assert_eq!(*site.asked.lock().unwrap(), ["https://acme.com/"]);
}
