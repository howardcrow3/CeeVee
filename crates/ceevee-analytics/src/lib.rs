//! Anonymous usage statistics: which CeeVee features people use and which they ignore.
//!
//! The app counts features by the commands the UI calls ([`command_feature`]), keeps the counts on this
//! computer, and at most once a day sends one summary to the High Turtle usage service
//! (`POST https://feedback.turtlebox.studio/v1/usage`; spec in the highturtle repo, feedback/USAGE.md).
//! The service only adds it to daily totals.
//!
//! Privacy rules, enforced by the types here rather than by care:
//! - A summary holds the app version, OS, processor type, license type, trial day, the week CeeVee was first
//!   opened, counts per feature id from [`CATALOG`], the ids used in the last 7 and 30 days, and error codes.
//!   There is no field for text, so resume, job, email or chat text cannot be added by mistake.
//! - There is no identifier at all: no install id, license key, machine hash or random client id.
//! - Always on, covered by the terms the person accepts at first run, and described in Settings (Howard's decision, 2026-12-05: the
//!   statistics are needed to run and improve CeeVee). Because there is no off switch, the summary must stay
//!   strictly anonymous. The earlier opt-in's answer is no longer used; everyone sees the new notice once.

use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::Duration;

use ceevee_db::Db;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Set once the person has accepted the terms in the first-run step. (The earlier opt-in kept its answer in
/// `analytics_consent`; that is no longer read.)
const NOTICE_KEY: &str = "usage_notice_seen";
const STATE_KEY: &str = "usage_state";
/// The random id of the earlier Google Analytics opt-in. Cleared at start; nothing reads it any more.
const OLD_ID_KEY: &str = "analytics_client_id";
/// Sites people asked "Add a job board" for since the last summary, kept by `ceevee-search`'s `boards`
/// module as `{ "indeed.com": { "email_alert": 2 } }`: only the bare domain and the method chosen.
const BOARDS_KEY: &str = "usage.boards";
/// How a requested site was handled; the only values the service accepts.
const BOARD_METHODS: &[&str] = &["direct", "feed", "email_alert", "extension", "unsupported"];
const MAX_BOARDS: usize = 60;
pub const USAGE_URL: &str = "https://feedback.turtlebox.studio/v1/usage";

/// Our own computers (the High Turtle team's) send no usage statistics, so they don't show up as installs on the
/// funnel dashboard. A computer is ours when the file `.turtlebox-internal` exists in the user's home folder
/// (macOS/Linux: `touch ~/.turtlebox-internal`; Windows PowerShell: `New-Item $HOME\.turtlebox-internal`).
/// The same marker works for Backer, CeeVee and Golden.
pub const INTERNAL_MARKER: &str = ".turtlebox-internal";

/// True on a computer marked as ours (see [`INTERNAL_MARKER`]).
pub fn our_machine() -> bool {
    let home = std::env::var_os("HOME")
        .filter(|v| !v.is_empty())
        .or_else(|| std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()));
    home.map(|h| our_machine_in(std::path::Path::new(&h)))
        .unwrap_or(false)
}

/// [`our_machine`] for a given home folder.
pub fn our_machine_in(home: &std::path::Path) -> bool {
    home.join(INTERNAL_MARKER).exists()
}

/// Whether the person has accepted the terms at first run (they cover the usage statistics). Nothing is
/// sent before that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Notice {
    Unseen,
    Seen,
}

/// Every feature id CeeVee reports. A change that adds a feature adds its id here, and to
/// [`command_feature`], in the same pull request. Ids are never reused for something else.
pub const CATALOG: &[&str] = &[
    "ceevee.jobs.view",
    "ceevee.jobs.search",
    "ceevee.jobs.dismiss",
    "ceevee.jobs.open_posting",
    "ceevee.jobs.people",
    "ceevee.jobs.starter_feed",
    "ceevee.boards.view",
    "ceevee.boards.add",
    "ceevee.boards.remove",
    "ceevee.companies.view",
    "ceevee.companies.add",
    "ceevee.companies.unwatch",
    "ceevee.job_types.view",
    "ceevee.job_types.edit",
    "ceevee.proposals.view",
    "ceevee.proposals.approve",
    "ceevee.proposals.skip",
    "ceevee.resume.import",
    "ceevee.resume.save",
    "ceevee.resume.gap",
    "ceevee.profile.apply_changes",
    "ceevee.documents.view",
    "ceevee.documents.edit",
    "ceevee.documents.undo",
    "ceevee.documents.chat_edit",
    "ceevee.documents.export_pdf",
    "ceevee.documents.export_word",
    "ceevee.documents.draft_for_job",
    "ceevee.applications.view",
    "ceevee.applications.add",
    "ceevee.applications.import",
    "ceevee.applications.prepare",
    "ceevee.applications.status",
    "ceevee.applications.save_draft",
    "ceevee.practice.questions",
    "ceevee.practice.feedback",
    "ceevee.practice.save",
    "ceevee.interview.calendar",
    "ceevee.interview.guide",
    "ceevee.interview.guide_make",
    "ceevee.interview.guide_answer",
    "ceevee.interview.guide_people",
    "ceevee.interview.day_page",
    "ceevee.chat.ask",
    "ceevee.chat.act",
    "ceevee.chat.form",
    "ceevee.ai.settings",
    "ceevee.ai.check",
    "ceevee.ai.turtle_page",
    "ceevee.model.download",
    "ceevee.mail.connect_imap",
    "ceevee.mail.connect_google",
    "ceevee.mail.disconnect",
    "ceevee.mail.sync",
    "ceevee.inbox.view",
    "ceevee.inbox.open_message",
    "ceevee.inbox.link_message",
    "ceevee.inbox.draft_reply",
    "ceevee.inbox.found_jobs",
    "ceevee.network.view",
    "ceevee.network.import_contacts",
    "ceevee.network.import_linkedin",
    "ceevee.network.tier",
    "ceevee.network.due",
    "ceevee.network.snooze",
    "ceevee.network.log_contact",
    "ceevee.network.goal",
    "ceevee.meetings.view",
    "ceevee.meetings.plan",
    "ceevee.meetings.finish",
    "ceevee.meetings.cancel",
    "ceevee.meetings.prep",
    "ceevee.meetings.calendar",
    "ceevee.intros.paths",
    "ceevee.intros.draft",
    "ceevee.intros.record",
    "ceevee.extension.approve",
    "ceevee.extension.deny",
    "ceevee.extension.disconnect",
    "ceevee.license.activate",
    "ceevee.license.deactivate",
    "ceevee.license.buy",
    "ceevee.update.install",
    "ceevee.feedback.send",
    "ceevee.help.log_folder",
    "ceevee.help.info_page",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    /// Its screen or panel was shown.
    Opened,
    /// Its main action ran.
    Used,
    /// Started but cancelled.
    Abandoned,
}

/// The feature a UI command stands for. Commands the app calls on its own (status, progress and
/// count polls, settings reads) are not counted, so the numbers reflect what people do.
pub fn command_feature(command: &str) -> Option<(&'static str, Signal)> {
    use Signal::*;
    Some(match command {
        "list_jobs" | "list_job_type_matches" => ("ceevee.jobs.view", Opened),
        "run_search" => ("ceevee.jobs.search", Used),
        "dismiss_job" => ("ceevee.jobs.dismiss", Used),
        "open_posting" => ("ceevee.jobs.open_posting", Used),
        "people_at_job" => ("ceevee.jobs.people", Opened),
        "set_starter_feed" => ("ceevee.jobs.starter_feed", Used),
        "list_job_boards" => ("ceevee.boards.view", Opened),
        "add_job_board" => ("ceevee.boards.add", Used),
        "remove_job_board" => ("ceevee.boards.remove", Used),
        "list_companies" => ("ceevee.companies.view", Opened),
        "add_company" => ("ceevee.companies.add", Used),
        "unwatch_company" => ("ceevee.companies.unwatch", Used),
        "list_categories" => ("ceevee.job_types.view", Opened),
        "create_category" | "update_category" | "delete_category" | "set_category_active" => {
            ("ceevee.job_types.edit", Used)
        }
        "list_proposals" => ("ceevee.proposals.view", Opened),
        "approve_proposal" => ("ceevee.proposals.approve", Used),
        "skip_proposal" => ("ceevee.proposals.skip", Used),
        "preview_resume_import" | "read_resume_file" => ("ceevee.resume.import", Opened),
        "save_base_resume" => ("ceevee.resume.save", Used),
        "resume_gap" => ("ceevee.resume.gap", Used),
        "apply_profile_changes" => ("ceevee.profile.apply_changes", Used),
        "list_documents" | "get_document" => ("ceevee.documents.view", Opened),
        "create_document" | "save_document" => ("ceevee.documents.edit", Used),
        "undo_document" | "redo_document" => ("ceevee.documents.undo", Used),
        "chat_edit_document" => ("ceevee.documents.chat_edit", Used),
        "export_document_pdf" | "show_in_folder" => ("ceevee.documents.export_pdf", Used),
        "export_document_docx" => ("ceevee.documents.export_word", Used),
        "draft_for_job" => ("ceevee.documents.draft_for_job", Used),
        "list_applications" => ("ceevee.applications.view", Opened),
        "add_application" => ("ceevee.applications.add", Used),
        "import_applications" => ("ceevee.applications.import", Used),
        "prepare_application" => ("ceevee.applications.prepare", Used),
        "set_application_status" => ("ceevee.applications.status", Used),
        "set_application_title" => ("ceevee.applications.title", Used),
        "save_job_draft" => ("ceevee.applications.save_draft", Used),
        "practice_questions" | "practice_notes" => ("ceevee.practice.questions", Opened),
        "practice_feedback" => ("ceevee.practice.feedback", Used),
        "practice_save" | "practice_delete" => ("ceevee.practice.save", Used),
        "interview_calendar_file" | "interview_google_calendar" => {
            ("ceevee.interview.calendar", Used)
        }
        "interview_guide" => ("ceevee.interview.guide", Opened),
        "interview_guide_make" => ("ceevee.interview.guide_make", Used),
        "interview_guide_answer" | "interview_guide_feedback" => {
            ("ceevee.interview.guide_answer", Used)
        }
        "interview_guide_people" => ("ceevee.interview.guide_people", Used),
        "interview_guide_site" => ("ceevee.interview.guide_site", Used),
        "interview_guide_news" => ("ceevee.interview.company_news", Used),
        "interview_day_pdf" => ("ceevee.interview.day_page", Used),
        "ask_model" => ("ceevee.chat.ask", Used),
        "chat_act" => ("ceevee.chat.act", Used),
        "form_chat" => ("ceevee.chat.form", Used),
        "set_ai_settings" => ("ceevee.ai.settings", Used),
        "ai_check" => ("ceevee.ai.check", Used),
        "open_turtle_ai_page" => ("ceevee.ai.turtle_page", Used),
        "start_model_download" => ("ceevee.model.download", Used),
        "cancel_model_download" => ("ceevee.model.download", Abandoned),
        "connect_imap" => ("ceevee.mail.connect_imap", Used),
        "connect_google" => ("ceevee.mail.connect_google", Used),
        "cancel_google_sign_in" => ("ceevee.mail.connect_google", Abandoned),
        "disconnect_mail_account" => ("ceevee.mail.disconnect", Used),
        "sync_mail" => ("ceevee.mail.sync", Used),
        "list_inbox" => ("ceevee.inbox.view", Opened),
        "open_message" => ("ceevee.inbox.open_message", Used),
        "link_message" => ("ceevee.inbox.link_message", Used),
        "draft_mail_reply" => ("ceevee.inbox.draft_reply", Used),
        "list_found_jobs" => ("ceevee.inbox.found_jobs", Opened),
        "confirm_found_job" => ("ceevee.inbox.found_jobs", Used),
        "dismiss_found_job" => ("ceevee.inbox.found_jobs", Abandoned),
        "move_found_job_to_network" => ("ceevee.inbox.found_jobs", Used),
        "list_people" => ("ceevee.network.view", Opened),
        "import_contacts" => ("ceevee.network.import_contacts", Used),
        "import_linkedin_connections" => ("ceevee.network.import_linkedin", Used),
        "set_person_tier" => ("ceevee.network.tier", Used),
        "people_due" => ("ceevee.network.due", Opened),
        "snooze_person" => ("ceevee.network.snooze", Used),
        "log_contact" => ("ceevee.network.log_contact", Used),
        "set_network_goal" => ("ceevee.network.goal", Used),
        "list_meetings" => ("ceevee.meetings.view", Opened),
        "plan_meeting" => ("ceevee.meetings.plan", Used),
        "finish_meeting" => ("ceevee.meetings.finish", Used),
        "cancel_meeting" => ("ceevee.meetings.cancel", Used),
        "meeting_prep" => ("ceevee.meetings.prep", Used),
        "meeting_calendar_file" => ("ceevee.meetings.calendar", Used),
        "intro_paths" => ("ceevee.intros.paths", Opened),
        "intro_draft" => ("ceevee.intros.draft", Used),
        "record_intro_ask" => ("ceevee.intros.record", Used),
        "extension_approve" => ("ceevee.extension.approve", Used),
        "extension_deny" => ("ceevee.extension.deny", Used),
        "extension_disconnect_all" => ("ceevee.extension.disconnect", Used),
        "activate_license" => ("ceevee.license.activate", Used),
        "deactivate_license" => ("ceevee.license.deactivate", Used),
        "open_license_page" => ("ceevee.license.buy", Used),
        "install_update" => ("ceevee.update.install", Used),
        "send_feedback" => ("ceevee.feedback.send", Used),
        "open_log_folder" => ("ceevee.help.log_folder", Used),
        "open_info_page" => ("ceevee.help.info_page", Used),
        _ => return None,
    })
}

pub fn known(id: &str) -> bool {
    CATALOG.contains(&id)
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Counts {
    #[serde(default)]
    pub opened: u32,
    #[serde(default)]
    pub used: u32,
    #[serde(default)]
    pub abandoned: u32,
}

/// What is kept on this computer between summaries (one settings row).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct State {
    /// Day of first run, "YYYY-MM-DD". Only its ISO week is ever sent.
    #[serde(default)]
    pub first_day: Option<String>,
    /// Day the last summary was sent (UTC).
    #[serde(default)]
    pub last_sent: Option<String>,
    #[serde(default)]
    pub counts: BTreeMap<String, Counts>,
    /// Feature id -> last day it was used.
    #[serde(default)]
    pub last_used: BTreeMap<String, String>,
    #[serde(default)]
    pub errors: BTreeMap<String, u32>,
}

impl State {
    pub fn mark(&mut self, id: &str, signal: Signal, today: &str) {
        if !known(id) {
            return;
        }
        let c = self.counts.entry(id.to_string()).or_default();
        match signal {
            Signal::Opened => c.opened = c.opened.saturating_add(1),
            Signal::Used => {
                c.used = c.used.saturating_add(1);
                self.last_used.insert(id.to_string(), today.to_string());
            }
            Signal::Abandoned => c.abandoned = c.abandoned.saturating_add(1),
        }
    }

    pub fn error(&mut self, code: &str) {
        *self.errors.entry(code.to_string()).or_default() += 1;
    }

    pub fn clear(&mut self) {
        self.counts.clear();
        self.last_used.clear();
        self.errors.clear();
    }

    pub fn due(&self, today: &str) -> bool {
        self.last_sent.as_deref() != Some(today)
    }

    pub fn sent(&mut self, today: &str) {
        self.last_sent = Some(today.to_string());
        self.counts.clear();
        self.errors.clear();
        let cutoff = days_before(today, 30);
        self.last_used
            .retain(|_, d| cutoff.as_deref().is_none_or(|c| d.as_str() > c));
    }
}

pub fn today_utc() -> String {
    chrono::Utc::now().date_naive().to_string()
}

fn days_before(today: &str, n: i64) -> Option<String> {
    let d: chrono::NaiveDate = today.parse().ok()?;
    Some((d - chrono::Duration::days(n)).to_string())
}

/// ISO week of a "YYYY-MM-DD" day, as "2026-W49".
pub fn iso_week(day: &str) -> Option<String> {
    use chrono::Datelike;
    let w = day.parse::<chrono::NaiveDate>().ok()?.iso_week();
    Some(format!("{}-W{:02}", w.year(), w.week()))
}

/// Build facts and license type for a summary.
#[derive(Debug, Clone)]
pub struct Facts {
    pub version: String,
    /// "windows" | "macos" | "linux"
    pub os: String,
    /// "x64" | "arm64" | "x86", if known.
    pub arch: Option<String>,
    /// "trial" | "paid" | "expired" | "none"
    pub license: String,
    pub trial_day: Option<i64>,
}

/// The JSON summary to send for `today` (UTC).
pub fn summary(state: &State, facts: &Facts, today: &str) -> Value {
    let mut features = serde_json::Map::new();
    for (id, c) in &state.counts {
        let mut f = serde_json::Map::new();
        for (k, v) in [
            ("opened", c.opened),
            ("used", c.used),
            ("abandoned", c.abandoned),
        ] {
            if v > 0 {
                f.insert(k.into(), json!(v));
            }
        }
        if !f.is_empty() {
            features.insert(id.clone(), Value::Object(f));
        }
    }
    let within = |n| {
        let cutoff = days_before(today, n);
        state
            .last_used
            .iter()
            .filter(|(_, d)| cutoff.as_deref().is_none_or(|c| d.as_str() > c))
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>()
    };
    let mut v = json!({
        "app": "ceevee",
        "version": facts.version,
        "os": facts.os,
        "license": facts.license,
        "features": features,
        "used_7d": within(7),
        "used_30d": within(30),
    });
    if let Some(a) = &facts.arch {
        v["arch"] = json!(a);
    }
    if facts.license == "trial" {
        if let Some(d) = facts.trial_day {
            v["trial_day"] = json!(d.clamp(0, 90));
        }
    }
    if let Some(w) = state.first_day.as_deref().and_then(iso_week) {
        v["install_week"] = json!(w);
    }
    if !state.errors.is_empty() {
        v["errors"] = json!(state.errors);
    }
    v
}

/// A site domain the service will accept: lowercase labels and a letters-only ending, 4 to 60 characters,
/// no address, path, port or login. Anything else is dropped before it can be sent.
pub fn board_domain_ok(d: &str) -> bool {
    let labels: Vec<&str> = d.split('.').collect();
    (4..=60).contains(&d.len())
        && (2..=5).contains(&labels.len())
        && labels.iter().all(|l| {
            !l.is_empty()
                && l.len() <= 42
                && !l.starts_with('-')
                && !l.ends_with('-')
                && l.chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
        })
        && labels.last().is_some_and(|t| {
            (2..=24).contains(&t.len()) && t.chars().all(|c| c.is_ascii_lowercase())
        })
}

/// The saved board requests, checked: only valid domains and known methods survive.
pub fn clean_boards(raw: &str) -> BTreeMap<String, BTreeMap<String, u32>> {
    let parsed: BTreeMap<String, BTreeMap<String, u32>> =
        serde_json::from_str(raw).unwrap_or_default();
    parsed
        .into_iter()
        .filter(|(d, _)| board_domain_ok(d))
        .map(|(d, m)| {
            let m: BTreeMap<_, _> = m
                .into_iter()
                .filter(|(k, n)| BOARD_METHODS.contains(&k.as_str()) && *n > 0)
                .map(|(k, n)| (k, n.min(100_000)))
                .collect();
            (d, m)
        })
        .filter(|(_, m)| !m.is_empty())
        .take(MAX_BOARDS)
        .collect()
}

/// The service: counts in memory, saved to the database by [`Analytics::flush`], sent by [`Analytics::send_if_due`].
pub struct Analytics {
    db: Db,
    state: Mutex<Option<State>>,
    endpoint: String,
    http: reqwest::Client,
}

impl Analytics {
    pub fn new(db: Db) -> Self {
        Self::with_endpoint(db, USAGE_URL)
    }

    pub fn with_endpoint(db: Db, endpoint: &str) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(20))
            .build()
            .unwrap_or_default();
        Self {
            db,
            state: Mutex::new(None),
            endpoint: endpoint.into(),
            http,
        }
    }

    /// Loads the saved counts and forgets the earlier opt-in's random id. Call once at start.
    pub async fn load(&self) {
        let saved: State = self
            .db
            .get_setting(STATE_KEY)
            .await
            .ok()
            .flatten()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();
        let _ = self.db.set_setting(OLD_ID_KEY, "").await;
        let mut g = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let st = g.get_or_insert(saved);
        if st.first_day.is_none() {
            st.first_day = Some(today_utc());
        }
    }

    pub async fn notice(&self) -> Notice {
        match self
            .db
            .get_setting(NOTICE_KEY)
            .await
            .ok()
            .flatten()
            .as_deref()
        {
            Some("1") => Notice::Seen,
            _ => Notice::Unseen,
        }
    }

    pub async fn notice_seen(&self) -> ceevee_core::Result<()> {
        self.db.set_setting(NOTICE_KEY, "1").await
    }

    /// Counts a UI command. Cheap and synchronous: safe to call for every command.
    pub fn command(&self, name: &str) {
        if let Some((id, signal)) = command_feature(name) {
            self.mark(id, signal);
        }
    }

    pub fn mark(&self, id: &str, signal: Signal) {
        if let Some(st) = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
        {
            st.mark(id, signal, &today_utc());
        }
    }

    pub fn error(&self, code: &str) {
        if let Some(st) = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .as_mut()
        {
            st.error(code);
        }
    }

    fn snapshot(&self) -> Option<State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Saves the counts so a restart does not lose them.
    pub async fn flush(&self) {
        if let Some(st) = self.snapshot() {
            if let Ok(s) = serde_json::to_string(&st) {
                let _ = self.db.set_setting(STATE_KEY, &s).await;
            }
        }
    }

    /// Sends today's summary if none was sent today. Never fails the caller.
    pub async fn send_if_due(&self, facts: &Facts) {
        let today = today_utc();
        // Our own computers send nothing (our_machine, ~/.turtlebox-internal).
        if our_machine() {
            return;
        }
        let Some(st) = self.snapshot() else { return };
        if !st.due(&today) {
            return;
        }
        // Nothing is sent until the person has accepted the terms, which include these statistics.
        if self.notice().await != Notice::Seen {
            return;
        }
        let mut body = summary(&st, facts, &today);
        let boards = clean_boards(
            &self
                .db
                .get_setting(BOARDS_KEY)
                .await
                .ok()
                .flatten()
                .unwrap_or_default(),
        );
        if !boards.is_empty() {
            body["boards"] = json!(boards);
        }
        let body = body.to_string();
        let res = self
            .http
            .post(&self.endpoint)
            .header("content-type", "application/json")
            .body(body)
            .send()
            .await;
        let done = match res {
            // 400: the service refused this summary's shape; drop it rather than send it again every day.
            Ok(r) => r.status().is_success() || r.status().as_u16() == 400,
            Err(e) => {
                tracing::debug!("usage send failed: {e}");
                false
            }
        };
        if done {
            if let Some(st) = self
                .state
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .as_mut()
            {
                st.sent(&today);
            }
            // What was sent is cleared.
            let _ = self.db.set_setting(BOARDS_KEY, "").await;
            self.flush().await;
        }
    }
}

#[cfg(test)]
mod tests;
