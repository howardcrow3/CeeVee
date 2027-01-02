//! A built-in directory of well-known employers and the job boards they use.
//!
//! Big employers rarely use their own name as a board name, and some boards (Workday above all)
//! cannot be found from a name at all. This list ships with the app and grows with each release.
//! An entry is only a candidate: it is checked against the live board before it is trusted, so a
//! company that moves boards costs one failed request, not a wrong answer.
//!
//! The list comes from public facts: each company's own careers page and the board systems' public
//! job feeds. `examples/directory_tool.rs` re-checks every entry and finds new ones; a weekly
//! workflow runs it and proposes the changes as a pull request.

use crate::companies::normalize_name;
use crate::sources::{Board, BoardKind};
use std::sync::OnceLock;

const DATA: &str = include_str!("directory.json");

/// One company and a board it may use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub kind: BoardKind,
    pub token: String,
}

#[derive(serde::Deserialize)]
struct File {
    entries: Vec<(String, String, String)>,
}

/// Every entry in the directory.
pub fn entries() -> &'static [Entry] {
    static ALL: OnceLock<Vec<Entry>> = OnceLock::new();
    ALL.get_or_init(|| {
        let file: File = serde_json::from_str(DATA).unwrap_or(File {
            entries: Vec::new(),
        });
        file.entries
            .into_iter()
            .filter_map(|(name, ats, token)| {
                Some(Entry {
                    name,
                    kind: BoardKind::parse(&ats)?,
                    token,
                })
            })
            .collect()
    })
}

/// The boards the directory lists for a company name or alias, most likely first.
pub fn lookup(name: &str, aliases: &[String]) -> Vec<Board> {
    let mut keys: Vec<String> = vec![normalize_name(name)];
    keys.extend(aliases.iter().map(|a| normalize_name(a)));
    keys.retain(|k| !k.is_empty());
    entries()
        .iter()
        .filter(|e| keys.contains(&normalize_name(&e.name)))
        .map(|e| Board {
            kind: e.kind,
            token: e.token.clone(),
            company: name.to_string(),
        })
        .collect()
}

#[cfg(test)]
mod tests;
