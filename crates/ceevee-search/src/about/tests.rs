use std::collections::HashMap;

use super::*;
use crate::companies;
use crate::sources::{FetchFuture, PageFuture};

/// Pages by address, with where each one ends up.
struct Web(HashMap<&'static str, (&'static str, &'static str)>);
impl Fetcher for Web {
    fn get(&self, _url: String) -> FetchFuture {
        Box::pin(async { Err(ceevee_core::Error::Other("not used".into())) })
    }
    fn get_page(&self, url: String) -> PageFuture {
        let page = self.0.get(url.as_str()).copied();
        Box::pin(async move {
            let (end, html) = page.ok_or_else(|| ceevee_core::Error::Other("404".into()))?;
            Ok((end.to_string(), html.to_string()))
        })
    }
}

fn site(url: &str, guessed: bool) -> Site {
    Site {
        url: url.into(),
        guessed,
    }
}

const HOME: &str = r#"<meta name="description" content="Acme makes maps &amp; routes for trucks.">
  <nav><a href="/product">Product</a>
  <a
     href="/company/about-us"><img></a><a href="/company/about-us">About us</a>
  <a href="/news/we-won-an-award">News: we won an award this year</a>
  <a href="https://acme.com/newsletter">Newsletter</a>
  <a href="https://news.acme.com/">Newsroom</a></nav>
  <p>Drivers in 12 countries use Acme every day.</p>"#;

#[tokio::test]
async fn reads_the_home_page_the_about_page_and_finds_the_newsroom() {
    let web = Web(HashMap::from([
        ("https://acme.com/", ("https://acme.com/", HOME)),
        (
            "https://acme.com/company/about-us",
            (
                "https://acme.com/company/about-us",
                "<nav>Home</nav><p>We are 300 people, based in Seattle.</p>",
            ),
        ),
    ]));
    let f = read(&web, &[site("https://acme.com/", false)], "Acme, Inc.")
        .await
        .unwrap();
    assert!(f.home.starts_with("Acme makes maps & routes for trucks."));
    assert!(f.home.contains("12 countries") && !f.home.contains("Product"));
    assert_eq!(f.about_url, "https://acme.com/company/about-us");
    assert_eq!(f.about, "We are 300 people, based in Seattle.");
    assert_eq!(f.press, "https://news.acme.com/");
}

#[tokio::test]
async fn a_usual_press_address_counts_only_when_it_is_a_press_page() {
    let home = "<p>Acme makes maps for trucks.</p>";
    let mut pages = HashMap::from([
        ("https://acme.com/", ("https://acme.com/", home)),
        // Sent back to the home page.
        ("https://acme.com/press", ("https://acme.com/", home)),
    ]);
    let at = [site("https://acme.com/", false)];
    let f = read(&Web(pages.clone()), &at, "Acme").await.unwrap();
    assert_eq!(f.press, "");
    pages.insert(
        "https://acme.com/newsroom",
        ("https://acme.com/newsroom", "<h1>Newsroom</h1>"),
    );
    let f = read(&Web(pages), &at, "Acme").await.unwrap();
    assert_eq!(f.press, "https://acme.com/newsroom");
}

#[tokio::test]
async fn a_guessed_site_must_name_the_company() {
    let web = Web(HashMap::from([(
        "https://orbitlabs.com/",
        (
            "https://orbitlabs.com/",
            "<p>This domain is for sale today.</p>",
        ),
    )]));
    let at = |guessed| [site("https://orbitlabs.com/", guessed)];
    assert_eq!(read(&web, &at(true), "Orbit Labs").await, None);
    assert!(read(&web, &at(false), "Orbit Labs").await.is_some());
}

#[tokio::test]
async fn knows_where_to_look_without_mistaking_a_job_board_for_the_company() {
    let db = Db::open_in_memory().await.unwrap();
    let id = companies::find_or_create(&db, "Orbit Labs, Inc.")
        .await
        .unwrap()
        .id;
    let urls = |posting: &'static str| {
        let db = db.clone();
        async move {
            let all = sites(&db, id, "Orbit Labs, Inc.", posting).await.unwrap();
            all.into_iter()
                .map(|s| (s.url, s.guessed))
                .collect::<Vec<_>>()
        }
    };
    let guess = ("https://orbitlabs.com/".to_string(), true);
    assert_eq!(urls("").await, std::slice::from_ref(&guess));
    companies::set_careers_url(&db, id, "https://boards.greenhouse.io/orbitlabs")
        .await
        .unwrap();
    assert_eq!(
        urls("Write to jobs@orbit-labs.io. Benefits by example.org.").await,
        [("https://orbit-labs.io/".to_string(), false), guess]
    );
    companies::set_careers_url(&db, id, "https://careers.orbit.dev/open")
        .await
        .unwrap();
    assert_eq!(urls("").await[0].0, "https://orbit.dev/");
    // The address the person gave is the only one used.
    companies::set_website(&db, id, " orbit.example.com ")
        .await
        .unwrap();
    assert_eq!(
        urls("").await,
        [("https://orbit.example.com/".to_string(), false)]
    );
    assert!(companies::set_website(&db, id, "not a site").await.is_err());
    companies::set_website(&db, id, "").await.unwrap();
    assert_eq!(urls("").await[0].0, "https://orbit.dev/");
}
