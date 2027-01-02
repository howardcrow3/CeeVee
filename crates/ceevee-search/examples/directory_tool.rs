//! Keeps `src/directory.json` honest.
//!
//!   cargo run -p ceevee-search --example directory_tool -- check [--prune]
//!       Reads every entry's live board. Prints the ones that no longer answer; with --prune
//!       removes those that fail twice.
//!   cargo run -p ceevee-search --example directory_tool -- discover names.txt
//!       For each company name in the file (one per line) that is not in the directory yet, looks
//!       for its board the same way the app does, and adds what it finds.
//!
//! Only public job feeds and companies' own public careers pages are read, a few requests at a
//! time, with the same plain user agent the app uses.

use ceevee_search::sources::{self, Board, HttpFetcher};
use ceevee_search::{directory, discover, resolve};
use futures_util::StreamExt;

const FILE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/src/directory.json");

fn save(rows: &[(String, String, String)]) {
    let mut rows = rows.to_vec();
    rows.sort_by(|a, b| (a.0.to_lowercase(), &a.1).cmp(&(b.0.to_lowercase(), &b.1)));
    rows.dedup();
    let lines: Vec<String> = rows
        .iter()
        .map(|r| serde_json::to_string(&[&r.0, &r.1, &r.2]).unwrap())
        .collect();
    let out = format!(
        "{{\"version\":1,\"entries\":[\n{}\n]}}\n",
        lines.join(",\n")
    );
    std::fs::write(FILE, out).expect("write directory.json");
}

fn current() -> Vec<(String, String, String)> {
    directory::entries()
        .iter()
        .map(|e| (e.name.clone(), e.kind.as_str().to_string(), e.token.clone()))
        .collect()
}

/// Whether an entry still answers. A site that is rate limiting or down says nothing about the
/// board, so those count as alive and are looked at again next week.
async fn alive(f: &HttpFetcher, e: &directory::Entry) -> bool {
    let b = Board {
        kind: e.kind,
        token: e.token.clone(),
        company: e.name.clone(),
    };
    for _ in 0..2 {
        match sources::fetch_page(f, &b, 0).await {
            Ok(body) => {
                if sources::parse_feed(&b, &body).is_ok() && sources::looks_real(&b, &body) {
                    return true;
                }
            }
            Err(err) => {
                let msg = err.to_string();
                if msg.contains("answered 429")
                    || msg.contains("answered 5")
                    || msg.contains("fetching")
                {
                    return true;
                }
            }
        }
        tokio::time::sleep(std::time::Duration::from_secs(3)).await;
    }
    false
}

#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let f = HttpFetcher::new().expect("http client");
    match args.first().map(String::as_str) {
        Some("check") => {
            let results: Vec<_> = futures_util::stream::iter(directory::entries())
                .map(|e| {
                    let f = &f;
                    async move { (e, alive(f, e).await) }
                })
                .buffer_unordered(4)
                .collect()
                .await;
            let dead: Vec<_> = results
                .iter()
                .filter(|(_, ok)| !ok)
                .map(|(e, _)| e)
                .collect();
            println!(
                "{} entries, {} answer, {} do not",
                results.len(),
                results.len() - dead.len(),
                dead.len()
            );
            for e in &dead {
                println!("dead: {} ({} {})", e.name, e.kind.as_str(), e.token);
            }
            if args.iter().any(|a| a == "--prune") {
                let keep: Vec<_> = current()
                    .into_iter()
                    .filter(|r| {
                        !dead
                            .iter()
                            .any(|d| d.name == r.0 && d.kind.as_str() == r.1 && d.token == r.2)
                    })
                    .collect();
                save(&keep);
            }
        }
        Some("discover") => {
            let path = args.get(1).expect("a names file");
            let names = std::fs::read_to_string(path).expect("read names");
            let have: Vec<String> = directory::entries()
                .iter()
                .map(|e| ceevee_search::companies::normalize_name(&e.name))
                .collect();
            let todo: Vec<String> = names
                .lines()
                .map(|l| l.trim().to_string())
                .filter(|n| {
                    !n.is_empty() && !have.contains(&ceevee_search::companies::normalize_name(n))
                })
                .collect();
            let found: Vec<_> = futures_util::stream::iter(todo)
                .map(|n| {
                    let f = &f;
                    async move {
                        let norm = ceevee_search::companies::normalize_name(&n);
                        let joined: String = norm.split(' ').collect();
                        let mut b = resolve::resolve(f, &n, &n).await;
                        if b.is_none() && joined.len() >= 3 {
                            for host in [
                                format!("https://www.{joined}.com"),
                                format!("https://{joined}.com"),
                            ] {
                                b = discover::find_board(f, &host, &n, Some(&norm)).await;
                                if b.is_some() {
                                    break;
                                }
                            }
                        }
                        (n, b)
                    }
                })
                .buffer_unordered(4)
                .collect()
                .await;
            let mut rows = current();
            let mut added = 0;
            for (n, b) in found {
                if let Some(b) = b {
                    println!("found: {n} -> {} {}", b.kind.as_str(), b.token);
                    rows.push((n, b.kind.as_str().to_string(), b.token));
                    added += 1;
                }
            }
            println!("added {added}");
            save(&rows);
        }
        _ => eprintln!("usage: directory_tool check [--prune] | discover names.txt"),
    }
}
