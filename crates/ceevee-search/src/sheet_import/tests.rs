use super::*;
use crate::sources::{self, FetchFuture, Fetcher, Probe, ProbeFuture};
use std::collections::HashMap;
use std::sync::atomic::AtomicBool;

const FIXTURE: &[u8] = include_bytes!("fixtures/job-export.xlsx");

fn t(rows: &[&[&str]]) -> Table {
    Table {
        rows: rows
            .iter()
            .map(|r| {
                r.iter()
                    .map(|c| Cell {
                        text: c.to_string(),
                        link: None,
                    })
                    .collect()
            })
            .collect(),
    }
}

#[test]
fn reads_a_workbook_with_links_on_the_job_titles() {
    let table = read(FIXTURE).unwrap();
    assert_eq!(table.rows.len(), 6);
    assert_eq!(table.rows[0][1].text, "Job Title");
    assert_eq!(
        table.rows[1][1].link.as_deref(),
        Some("https://job-boards.greenhouse.io/acme/jobs/1111111")
    );
    assert_eq!(table.rows[5][1].link, None);
    let m = guess(&table);
    assert_eq!(
        (m.company, m.title, m.location),
        (Some(0), Some(1), Some(2))
    );
    // "CoDescription" is about the company, not the job.
    assert_eq!((m.about_company, m.description), (Some(3), Some(4)));
    let x = extract(&table, &m);
    assert_eq!(x.candidates.len(), 5);
    assert_eq!(x.candidates[0].company, "Acme Corp");
    assert_eq!(
        x.candidates[2].url.as_deref(),
        Some("https://jobs.lever.co/globex/3c27d8b2-bdef-4a0c-8507-092ef90fab33")
    );
    assert_eq!(x.candidates[4].url, None);
    assert_eq!(
        x.candidates[0].about_company.as_deref(),
        Some("Makes anvils for the cloud.")
    );
}

#[test]
fn finds_columns_when_headers_vary_and_start_below_a_title_row() {
    let table = t(&[
        &["Exported from Some Site", "", "", ""],
        &["Employer", "Position", "Apply Link", "City"],
        &["Acme", "Analyst", "https://x.test/a", "Ohio"],
        &["", "", "", ""],
        &["Globex", "", "https://x.test/b", ""],
        &["Acme", "Analyst", "https://x.test/a", "Ohio"],
    ]);
    let m = guess(&table);
    assert_eq!(m.header, 1);
    assert_eq!(
        (m.company, m.title, m.url, m.location),
        (Some(0), Some(1), Some(2), Some(3))
    );
    let x = extract(&table, &m);
    assert_eq!(x.candidates.len(), 1);
    assert_eq!(x.skipped, 1);
    assert_eq!(x.repeated, 1);
}

#[test]
fn finds_a_link_column_by_what_it_holds() {
    let table = t(&[
        &["Company", "Role", "Where", "Page"],
        &["Acme", "Analyst", "Ohio", "https://x.test/a"],
        &["Globex", "Planner", "Utah", "https://x.test/b"],
    ]);
    assert_eq!(guess(&table).url, Some(3));
}

#[test]
fn reads_csv_with_semicolons_and_a_byte_order_mark() {
    let table =
        read(b"\xef\xbb\xbfCompany;Job Title;Link\nAcme;Analyst;https://x.test/a\n").unwrap();
    let m = guess(&table);
    let x = extract(&table, &m);
    assert_eq!(x.candidates[0].title, "Analyst");
    assert_eq!(x.candidates[0].url.as_deref(), Some("https://x.test/a"));
}

#[test]
fn the_ai_answer_is_checked_against_the_sheet() {
    let table = t(&[&["a", "b", "c"], &["x", "y", "z"]]);
    assert!(ai_prompt(&table).contains("0: a"));
    let m = from_ai(
        "Sure! {\"company\":0,\"title\":1,\"location\":9,\"url\":null}",
        &table,
    )
    .unwrap();
    assert_eq!(
        (m.company, m.title, m.location, m.url),
        (Some(0), Some(1), None, None)
    );
    assert!(from_ai("{\"company\":0}", &table).is_none());
    assert!(from_ai("no idea", &table).is_none());
}

fn probe(status: u16, final_url: &str, body: &str) -> Probe {
    Probe {
        status,
        final_url: final_url.into(),
        body: body.into(),
    }
}

#[test]
fn judges_an_opened_page() {
    let url = "https://www.initech.example/careers/roles/42";
    assert!(matches!(
        classify(url, &probe(404, url, "")),
        LinkState::Expired { .. }
    ));
    assert!(matches!(
        classify(url, &probe(410, url, "")),
        LinkState::Expired { .. }
    ));
    assert!(matches!(
        classify(url, &probe(0, url, "")),
        LinkState::Unchecked { .. }
    ));
    assert!(matches!(
        classify(url, &probe(403, url, "")),
        LinkState::Unchecked { .. }
    ));
    assert!(matches!(
        classify(url, &probe(503, url, "")),
        LinkState::Unchecked { .. }
    ));
    assert_eq!(
        classify(
            url,
            &probe(200, url, "<h1>Product Lead</h1><p>Apply now</p>")
        ),
        LinkState::Live
    );
    // 200 OK, but the page says it is closed.
    assert!(matches!(
        classify(
            url,
            &probe(
                200,
                url,
                "<h1>Sorry</h1><p>This job is no longer available.</p>"
            )
        ),
        LinkState::Expired { .. }
    ));
    // Redirected to a search page, or to a board with an error flag.
    assert!(matches!(
        classify(
            url,
            &probe(200, "https://www.initech.example/careers", "<p>Jobs</p>")
        ),
        LinkState::Expired { .. }
    ));
    assert!(matches!(
        classify(
            url,
            &probe(200, "https://boards.example/acme?error=true", "<p>x</p>")
        ),
        LinkState::Expired { .. }
    ));
    assert!(matches!(
        classify(
            url,
            &probe(200, "https://www.initech.example/login?next=1", "<p>x</p>")
        ),
        LinkState::Unchecked { .. }
    ));
    // A move to another address for the same job is kept.
    assert_eq!(
        classify(
            url,
            &probe(200, "https://jobs.initech.example/roles/42", "<p>Lead</p>")
        ),
        LinkState::Moved {
            url: "https://jobs.initech.example/roles/42".into()
        }
    );
}

#[test]
fn a_long_page_that_mentions_closing_in_passing_is_still_live() {
    let url = "https://x.test/jobs/9";
    let body = format!(
        "<p>{}</p><p>Some roles are no longer open elsewhere.</p>",
        "Great job. ".repeat(900)
    );
    assert_eq!(classify(url, &probe(200, url, &body)), LinkState::Live);
}

#[test]
fn names_a_job_by_its_id() {
    assert_eq!(
        job_id("https://job-boards.greenhouse.io/affirm/jobs/8044715003").as_deref(),
        Some("8044715003")
    );
    assert_eq!(
        job_id("https://jobs.lever.co/o/3c27d8b2-bdef-4a0c-8507-092ef90fab33/apply").as_deref(),
        Some("3c27d8b2-bdef-4a0c-8507-092ef90fab33")
    );
    assert_eq!(
        job_id("https://x.wd5.myworkdayjobs.com/en-US/Site/job/US/Director--PM_R12525").as_deref(),
        Some("r12525")
    );
    assert!(same_posting(
        "https://job-boards.greenhouse.io/acme/jobs/1111111",
        "https://boards.greenhouse.io/acme/jobs/1111111?gh_src=x"
    ));
    assert!(!same_posting(
        "https://x.test/jobs/1111111",
        "https://x.test/jobs/11111112"
    ));
    assert!(same_posting(
        "https://x.wd5.myworkdayjobs.com/Site/job/US/PM_R12525/apply",
        "https://x.wd5.myworkdayjobs.com/en-US/Site/job/US/PM_R12525"
    ));
}

struct Fake {
    pages: HashMap<String, Probe>,
    feeds: HashMap<String, String>,
}

impl Fetcher for Fake {
    fn get(&self, url: String) -> FetchFuture {
        let r = self.feeds.get(&url).cloned();
        Box::pin(async move { r.ok_or_else(|| ceevee_core::Error::Other("answered 404".into())) })
    }
    fn probe(&self, url: String) -> ProbeFuture {
        let r = self.pages.get(&url).cloned().unwrap_or(Probe {
            status: 0,
            final_url: url,
            body: String::new(),
        });
        Box::pin(async move { r })
    }
}

fn greenhouse(jobs: &[(&str, &str, &str)]) -> String {
    let items: Vec<String> = jobs
        .iter()
        .map(|(t, u, l)| format!("{{\"title\":\"{t}\",\"absolute_url\":\"{u}\",\"location\":{{\"name\":\"{l}\"}},\"content\":\"\"}}"))
        .collect();
    format!("{{\"jobs\":[{}]}}", items.join(","))
}

fn candidates() -> Vec<Candidate> {
    let table = read(FIXTURE).unwrap();
    extract(&table, &guess(&table)).candidates
}

#[tokio::test]
async fn checks_each_link_and_repairs_a_dead_one_from_the_board() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let cands = candidates();
    // Acme's board lists the first job (same id), and has moved the second to a new id.
    let feed = greenhouse(&[
        (
            "Director, Product Management",
            "https://job-boards.greenhouse.io/acme/jobs/1111111",
            "Remote - US",
        ),
        (
            "Senior Director, Product Management",
            "https://job-boards.greenhouse.io/acme/jobs/9999999",
            "Remote - US",
        ),
        (
            "Chef",
            "https://job-boards.greenhouse.io/acme/jobs/5",
            "Paris",
        ),
    ]);
    let fetcher = Fake {
        feeds: HashMap::from([(
            "https://boards-api.greenhouse.io/v1/boards/acme/jobs?content=true".to_string(),
            feed,
        )]),
        pages: HashMap::from([(
            "https://www.initech.example/careers/roles/42?gh_jid=42".to_string(),
            probe(
                404,
                "https://www.initech.example/careers/roles/42?gh_jid=42",
                "",
            ),
        )]),
    };
    let seen = std::sync::Mutex::new(Vec::new());
    let out = check_all(
        &db,
        &fetcher,
        &cands,
        &|d, n| seen.lock().unwrap().push((d, n)),
        &AtomicBool::new(false),
    )
    .await;
    assert_eq!(out[0].state, LinkState::Live);
    assert_eq!(
        out[1].state,
        LinkState::Replaced {
            url: "https://job-boards.greenhouse.io/acme/jobs/9999999".into(),
            title: "Senior Director, Product Management".into()
        }
    );
    // Globex's Lever board did not answer, and the page itself did not either.
    assert!(matches!(out[2].state, LinkState::Unchecked { .. }));
    assert!(matches!(out[3].state, LinkState::Expired { .. }));
    assert_eq!(out[4].state, LinkState::NoLink);
    let seen = seen.lock().unwrap();
    assert_eq!(seen.len(), 5);
    assert!(seen.iter().all(|(_, n)| *n == 5));
    assert_eq!(
        out[1].state.keep_url("old").as_deref(),
        Some("https://job-boards.greenhouse.io/acme/jobs/9999999")
    );
    assert_eq!(out[3].state.keep_url("old"), None);
}

#[tokio::test]
async fn a_job_the_board_no_longer_lists_is_expired() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let cands = candidates();
    let feed = greenhouse(&[(
        "Chef",
        "https://job-boards.greenhouse.io/acme/jobs/5",
        "Paris",
    )]);
    let fetcher = Fake {
        feeds: HashMap::from([(
            "https://boards-api.greenhouse.io/v1/boards/acme/jobs?content=true".to_string(),
            feed,
        )]),
        pages: HashMap::new(),
    };
    let out = check_all(
        &db,
        &fetcher,
        &cands[..2],
        &|_, _| {},
        &AtomicBool::new(false),
    )
    .await;
    assert!(matches!(out[0].state, LinkState::Expired { .. }));
    assert!(matches!(out[1].state, LinkState::Expired { .. }));
}

#[tokio::test]
async fn stopping_leaves_the_rest_unchecked() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let cands = candidates();
    let fetcher = Fake {
        feeds: HashMap::new(),
        pages: HashMap::new(),
    };
    let out = check_all(&db, &fetcher, &cands, &|_, _| {}, &AtomicBool::new(true)).await;
    assert!(out
        .iter()
        .all(|c| !matches!(c.state, LinkState::Live | LinkState::Expired { .. })));
}

#[tokio::test]
async fn adds_jobs_once_and_recognizes_what_is_already_there() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let cands = candidates();
    assert!(known(&db, &cands).await.unwrap().is_empty());
    let jobs: Vec<_> = cands[..2]
        .iter()
        .map(|c| (c.clone(), c.url.clone().unwrap()))
        .collect();
    let s = add_jobs(&db, &jobs, &sources::now_iso()).await.unwrap();
    assert_eq!((s.added, s.existing), (2, 0));
    // The same file again: known by link, and by company and title when the link differs.
    let mut again = cands.clone();
    again[1].url = Some("https://elsewhere.example/other-link".into());
    assert_eq!(known(&db, &again).await.unwrap(), vec![0, 1]);
    let s = add_jobs(&db, &jobs, &sources::now_iso()).await.unwrap();
    assert_eq!((s.added, s.existing), (0, 2));
}

#[tokio::test]
async fn offers_each_company_once_with_what_the_file_says_about_it() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    crate::companies::watch(&db, "Hooli").await.unwrap();
    let offers = company_offers(&db, &candidates()).await.unwrap();
    assert_eq!(offers.len(), 4);
    assert_eq!(offers[0].name, "Acme Corp");
    assert_eq!(offers[0].jobs, 2);
    assert_eq!(
        offers[0].about.as_deref(),
        Some("Makes anvils for the cloud.")
    );
    assert!(offers.iter().find(|o| o.name == "Hooli").unwrap().watched);
    assert!(!offers[0].watched);
}

#[test]
fn builds_the_board_page_for_one_job() {
    use crate::sources::BoardKind;
    assert_eq!(
        detail_url(
            BoardKind::Workday,
            "acme:5:Careers",
            "https://acme.wd5.myworkdayjobs.com/en-US/Careers/job/US-Remote/Director-PM_R12525/apply"
        )
        .as_deref(),
        Some("https://acme.wd5.myworkdayjobs.com/wday/cxs/acme/Careers/job/US-Remote/Director-PM_R12525")
    );
    assert_eq!(
        detail_url(
            BoardKind::SmartRecruiters,
            "acme",
            "https://api.smartrecruiters.com/v1/companies/acme/postings/744000154182556"
        )
        .as_deref(),
        Some("https://api.smartrecruiters.com/v1/companies/acme/postings/744000154182556")
    );
    assert_eq!(
        detail_url(BoardKind::Greenhouse, "acme", "https://x.test/1"),
        None
    );
}

#[test]
fn a_different_level_is_a_different_job() {
    let c = Candidate {
        row: 2,
        company: "Acme".into(),
        title: "Director, Product Management - AI".into(),
        location: None,
        url: None,
        description: None,
        about_company: None,
        pay: None,
    };
    let post = |title: &str| crate::postings::NewPosting {
        title: title.into(),
        url: "https://x.test/9".into(),
        ..Default::default()
    };
    assert!(find_replacement(&c, &[post("Sr. Director, Product Management (AI)")]).is_none());
    assert!(find_replacement(&c, &[post("Director, Product Management (AI)")]).is_some());
}

#[tokio::test]
async fn a_long_board_list_is_not_proof_a_job_is_gone() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let mk = |url: &str| Candidate {
        row: 2,
        company: "Acme".into(),
        title: "Director of Widgets".into(),
        location: None,
        url: Some(url.into()),
        description: None,
        about_company: None,
        pay: None,
    };
    let live = "https://acme.wd5.myworkdayjobs.com/en-US/Careers/job/US/Director-Widgets_R1";
    let gone = "https://acme.wd5.myworkdayjobs.com/en-US/Careers/job/US/Director-Widgets_R2";
    let busy = "https://acme.wd5.myworkdayjobs.com/en-US/Careers/job/US/Director-Widgets_R3";
    let detail = |r: &str| {
        format!(
            "https://acme.wd5.myworkdayjobs.com/wday/cxs/acme/Careers/job/US/Director-Widgets_{r}"
        )
    };
    let fetcher = Fake {
        feeds: HashMap::new(),
        pages: HashMap::from([
            (detail("R1"), probe(200, "x", "{}")),
            (detail("R2"), probe(404, "x", "")),
            (detail("R3"), probe(429, "x", "")),
        ]),
    };
    let cands = [mk(live), mk(gone), mk(busy)];
    let out = check_all(&db, &fetcher, &cands, &|_, _| {}, &AtomicBool::new(false)).await;
    assert_eq!(out[0].state, LinkState::Live);
    assert!(matches!(out[1].state, LinkState::Expired { .. }));
    assert!(matches!(out[2].state, LinkState::Unchecked { .. }));
}

#[tokio::test]
async fn a_session_goes_from_file_to_saved_jobs() {
    let db = ceevee_db::Db::open_in_memory().await.unwrap();
    let mut s = Session::open("jobs.xlsx", FIXTURE).unwrap();
    assert_eq!(s.view().jobs.len(), 5);
    assert!(
        s.view().jobs.iter().all(|j| !j.selected),
        "nothing is picked before the check"
    );
    s.refresh_known(&db).await.unwrap();
    let fetcher = Fake {
        feeds: HashMap::from([(
            "https://boards-api.greenhouse.io/v1/boards/acme/jobs?content=true".to_string(),
            greenhouse(&[(
                "Director, Product Management",
                "https://job-boards.greenhouse.io/acme/jobs/1111111",
                "Remote - US",
            )]),
        )]),
        pages: HashMap::new(),
    };
    let cands = s.candidates().to_vec();
    let done = Session::check(&cands, &s.progress, &db, &fetcher).await;
    assert!(!s
        .progress
        .running
        .load(std::sync::atomic::Ordering::Relaxed));
    s.set_checked(done);
    let v = s.view();
    let picked: Vec<usize> = v
        .jobs
        .iter()
        .filter(|j| j.selected)
        .map(|j| j.index)
        .collect();
    // Acme's first job is live; Globex and Initech could not be checked; one is dead, one has no link.
    assert_eq!(picked, vec![0, 2, 3]);
    let c = s.counts();
    assert_eq!(
        (c.total, c.live, c.expired, c.unchecked, c.no_link),
        (5, 1, 1, 2, 1)
    );
    let sum = s.add(&db, &picked, &sources::now_iso()).await.unwrap();
    assert_eq!((sum.added, sum.existing), (3, 0));
    // Choosing a dead job anyway stores it under its own link; one with no link is skipped.
    let sum = s.add(&db, &[1, 4], &sources::now_iso()).await.unwrap();
    assert_eq!((sum.added, sum.no_link), (1, 1));
    // A second look at the file knows them.
    s.refresh_known(&db).await.unwrap();
    assert_eq!(s.view().jobs.iter().filter(|j| j.known).count(), 4);
    assert_eq!(s.view().jobs.iter().filter(|j| j.selected).count(), 0);
}

#[test]
fn a_wrong_guess_can_be_fixed_by_choosing_columns() {
    let mut s = Session::open("x.csv", b"Name,What,Link\nAcme,Analyst,https://x.test/1\n").unwrap();
    assert!(!s.mapping().complete());
    let mut m = s.mapping().clone();
    m.company = Some(0);
    m.title = Some(1);
    s.set_mapping(m);
    assert_eq!(s.view().jobs.len(), 1);
    assert_eq!(s.view().headers, vec!["Name", "What", "Link"]);
    assert!(Session::open("empty.csv", b"Company,Title\n").is_err());
}
