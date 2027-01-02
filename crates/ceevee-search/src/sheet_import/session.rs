//! One import in progress: the file as read, the columns chosen, what is already known, and the
//! results of the link check. The app keeps one of these while the person reviews a file; the
//! chat and the screen both work on it.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;

use ceevee_core::{Error, Result};
use ceevee_db::Db;

use super::{
    add_jobs, check_all, company_offers, extract, guess, known, read, Candidate, Checked,
    CompanyOffer, Extracted, LinkState, Mapping, Summary, Table,
};
use crate::sources::Fetcher;

/// How far a link check has got. Shared with the task that runs it, so it can be read any time.
#[derive(Debug, Default)]
pub struct Progress {
    pub done: AtomicUsize,
    pub total: AtomicUsize,
    pub running: AtomicBool,
    pub cancel: AtomicBool,
}

/// What the screen and the chat show about one job.
#[derive(Debug, Clone, PartialEq)]
pub struct JobView {
    pub index: usize,
    pub row: usize,
    pub company: String,
    pub title: String,
    pub location: Option<String>,
    pub url: Option<String>,
    /// CeeVee already has this job.
    pub known: bool,
    /// `None` until the link has been checked.
    pub state: Option<LinkState>,
    /// Whether it should be added unless the person says otherwise.
    pub selected: bool,
}

/// The file as the person sees it.
#[derive(Debug, Clone, PartialEq)]
pub struct View {
    pub name: String,
    /// The column names, so the person can fix a wrong guess.
    pub headers: Vec<String>,
    pub mapping: Mapping,
    pub skipped: usize,
    pub repeated: usize,
    pub jobs: Vec<JobView>,
    pub checked: bool,
}

pub struct Session {
    pub name: String,
    table: Table,
    mapping: Mapping,
    extracted: Extracted,
    known: Vec<bool>,
    checked: Option<Vec<Checked>>,
    pub progress: Arc<Progress>,
}

impl Session {
    /// Read a file. The columns are guessed; `mapping()` says if they could not be.
    pub fn open(name: &str, bytes: &[u8]) -> Result<Self> {
        let table = read(bytes)?;
        if table.rows.len() < 2 {
            return Err(Error::Invalid("That file has no jobs in it.".into()));
        }
        let mapping = guess(&table);
        let extracted = extract(&table, &mapping);
        Ok(Self {
            name: name.to_string(),
            known: vec![false; extracted.candidates.len()],
            table,
            mapping,
            extracted,
            checked: None,
            progress: Arc::new(Progress::default()),
        })
    }

    pub fn table(&self) -> &Table {
        &self.table
    }

    pub fn mapping(&self) -> &Mapping {
        &self.mapping
    }

    pub fn candidates(&self) -> &[Candidate] {
        &self.extracted.candidates
    }

    /// Use these columns instead (the person's fix, or the AI's answer). Clears any check.
    pub fn set_mapping(&mut self, m: Mapping) {
        self.extracted = extract(&self.table, &m);
        self.known = vec![false; self.extracted.candidates.len()];
        self.mapping = m;
        self.checked = None;
    }

    /// Look up which jobs CeeVee already has.
    pub async fn refresh_known(&mut self, db: &Db) -> Result<()> {
        let mut k = vec![false; self.extracted.candidates.len()];
        for i in known(db, &self.extracted.candidates).await? {
            k[i] = true;
        }
        self.known = k;
        Ok(())
    }

    pub fn set_checked(&mut self, c: Vec<Checked>) {
        self.checked = Some(c);
    }

    pub fn is_checked(&self) -> bool {
        self.checked.is_some()
    }

    fn state_of(&self, i: usize) -> Option<&LinkState> {
        self.checked
            .as_ref()?
            .iter()
            .find(|c| c.index == i)
            .map(|c| &c.state)
    }

    pub fn view(&self) -> View {
        let jobs = self
            .extracted
            .candidates
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let state = self.state_of(i).cloned();
                let keep = match &state {
                    Some(s) => !matches!(s, LinkState::Expired { .. } | LinkState::NoLink),
                    None => false,
                };
                JobView {
                    index: i,
                    row: c.row,
                    company: c.company.clone(),
                    title: c.title.clone(),
                    location: c.location.clone(),
                    url: c.url.clone(),
                    known: self.known[i],
                    selected: keep && !self.known[i],
                    state,
                }
            })
            .collect();
        View {
            name: self.name.clone(),
            headers: self
                .table
                .rows
                .get(self.mapping.header)
                .map(|r| r.iter().map(|c| c.text.clone()).collect())
                .unwrap_or_default(),
            mapping: self.mapping.clone(),
            skipped: self.extracted.skipped,
            repeated: self.extracted.repeated,
            jobs,
            checked: self.checked.is_some(),
        }
    }

    /// Run the link check, reporting progress through `self.progress`. Returns the results; the
    /// caller stores them with `set_checked` (so the session is not locked while it runs).
    pub async fn check(
        cands: &[Candidate],
        progress: &Progress,
        db: &Db,
        fetcher: &dyn Fetcher,
    ) -> Vec<Checked> {
        progress.total.store(cands.len(), Ordering::Relaxed);
        progress.done.store(0, Ordering::Relaxed);
        progress.cancel.store(false, Ordering::Relaxed);
        progress.running.store(true, Ordering::Relaxed);
        let out = check_all(
            db,
            fetcher,
            cands,
            &|d, _| progress.done.store(d, Ordering::Relaxed),
            &progress.cancel,
        )
        .await;
        progress.running.store(false, Ordering::Relaxed);
        out
    }

    /// Add the chosen jobs (by position in `view().jobs`). A job whose link is dead is added with
    /// its original link only when the person chose it anyway; a row with no link is skipped.
    pub async fn add(&self, db: &Db, chosen: &[usize], now: &str) -> Result<Summary> {
        let mut jobs = Vec::new();
        let mut skipped = 0;
        for &i in chosen {
            let Some(c) = self.extracted.candidates.get(i) else {
                continue;
            };
            let url = match (self.state_of(i), c.url.as_deref()) {
                (Some(s), Some(orig)) => s.keep_url(orig).or_else(|| Some(orig.to_string())),
                (None, Some(orig)) => Some(orig.to_string()),
                (_, None) => None,
            };
            match url {
                Some(u) => jobs.push((c.clone(), u)),
                None => skipped += 1,
            }
        }
        let mut s = add_jobs(db, &jobs, now).await?;
        s.no_link = skipped;
        Ok(s)
    }

    /// The companies in the file, for the watch offer.
    pub async fn companies(&self, db: &Db) -> Result<Vec<CompanyOffer>> {
        company_offers(db, &self.extracted.candidates).await
    }

    /// How many jobs fall in each group, for a one-line summary.
    pub fn counts(&self) -> Counts {
        let v = self.view();
        let mut n = Counts {
            total: v.jobs.len(),
            ..Counts::default()
        };
        for j in &v.jobs {
            if j.known {
                n.known += 1;
            }
            match &j.state {
                Some(LinkState::Live) => n.live += 1,
                Some(LinkState::Moved { .. }) => n.live += 1,
                Some(LinkState::Replaced { .. }) => n.repaired += 1,
                Some(LinkState::Expired { .. }) => n.expired += 1,
                Some(LinkState::Unchecked { .. }) => n.unchecked += 1,
                Some(LinkState::NoLink) => n.no_link += 1,
                None => {}
            }
        }
        n
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Counts {
    pub total: usize,
    pub known: usize,
    pub live: usize,
    pub repaired: usize,
    pub expired: usize,
    pub unchecked: usize,
    pub no_link: usize,
}
