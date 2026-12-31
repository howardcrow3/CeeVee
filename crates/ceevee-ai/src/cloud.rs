//! Turtle AI cloud: the optional High Turtle AI service (`https://ai.turtlebox.studio`, AWS
//! Bedrock), used in place of the local model for the features the person chose.
//!
//! The API is documented in the highturtle repository, `ai/README.md`. In short: every request is
//! signed with this install's Ed25519 key (the same key "Send feedback" uses), `POST /v1/session`
//! trades the activated licence for a one-hour token, `POST /v1/task` answers one rendered task
//! prompt with JSON, and `POST /v1/chat` streams a chat answer as NDJSON.
//!
//! Nothing here decides anything on its own: [`AiSettings`] says where each [`Feature`] runs, and
//! [`routed::RoutedBackend`] asks the cloud first and falls back to the local model whenever the
//! cloud can't answer (no credits, rate limit, service paused, offline), so a request is never lost.

pub mod client;
pub mod news;
pub mod redact;
pub mod routed;

use chrono::{DateTime, Datelike, TimeZone, Utc};
use serde::{Deserialize, Serialize};
use specta::Type;

pub use client::{CloudClient, CloudConfig, CloudStatus, Health, LastAnswer, Signer};
pub use routed::RoutedBackend;

pub const BASE_URL: &str = "https://ai.turtlebox.studio";
/// The `x-ht-app` value and the prefix of every task name.
pub const APP_ID: &str = "ceevee";

/// Where AI runs. There is no "off": AI is what CeeVee does, so the only choice is where.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type, Default)]
#[serde(rename_all = "snake_case")]
pub enum Engine {
    #[default]
    Local,
    Cloud,
}

/// A group of tasks the person can send to the cloud or keep local, one switch each in Settings.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type,
)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    Tailor,
    CoverLetter,
    Score,
    Interview,
    Chat,
    Reading,
    Email,
}

/// What a feature is called, what it sends and what it usually costs, for the Settings list.
#[derive(Debug, Clone, Serialize, Type)]
pub struct FeatureInfo {
    pub feature: Feature,
    pub label: &'static str,
    /// What is sent when it runs in the cloud.
    pub sends: &'static str,
    /// Typical credits for one use. One credit is $0.001 of model cost.
    pub credits: u32,
    /// What one use is, after "about N credits".
    pub per: &'static str,
}

impl Feature {
    pub const ALL: [Feature; 7] = [
        Feature::Tailor,
        Feature::CoverLetter,
        Feature::Score,
        Feature::Interview,
        Feature::Chat,
        Feature::Reading,
        Feature::Email,
    ];

    /// The feature a task belongs to. Unknown or missing tasks count as chat.
    pub fn of_task(task: Option<&str>) -> Feature {
        match task.unwrap_or("chat") {
            "tailor_resume" => Feature::Tailor,
            "write_cover_letter" => Feature::CoverLetter,
            "score_match" => Feature::Score,
            "interview_questions"
            | "interview_feedback"
            | "interview_guide"
            | "interview_about"
            | "interview_news" => Feature::Interview,
            "import_resume" | "extract_posting" => Feature::Reading,
            // These read the employer's emails, or the names found in them, so they follow the
            // switch for emails.
            "label_email"
            | "draft_reply"
            | "interview_process"
            | "interview_asks"
            | "form_fill_interviewers" => Feature::Email,
            _ => Feature::Chat,
        }
    }

    /// The task names the service knows (`ai/README.md`, Tasks). Anything else is sent as chat.
    pub fn cloud_task(task: Option<&str>) -> String {
        const KNOWN: [&str; 10] = [
            "tailor_resume",
            "write_cover_letter",
            "import_resume",
            "extract_posting",
            "score_match",
            "label_email",
            "draft_reply",
            "interview_questions",
            "interview_feedback",
            "chat",
        ];
        let t = match task {
            // The parts of the interview guide run as the service's interview task.
            Some(
                "interview_guide" | "interview_about" | "interview_news" | "interview_process"
                | "interview_asks",
            ) => "interview_questions",
            t => t.filter(|t| KNOWN.contains(t)).unwrap_or("chat"),
        };
        format!("{APP_ID}.{t}")
    }

    /// Credit estimates use the plan's prices: Sonnet for tailoring and letters (8k in, 2k out is
    /// about $0.04), Haiku for the rest (a few thousand tokens is about $0.001).
    pub fn info(self) -> FeatureInfo {
        let (label, sends, credits, per) = match self {
            Feature::Tailor => (
                "Tailor resume to a job",
                "Your resume and the job listing",
                40,
                "resume",
            ),
            Feature::CoverLetter => (
                "Cover letters",
                "Your profile and the job listing",
                40,
                "letter",
            ),
            Feature::Score => (
                "Score job fit",
                "Your profile and the job listing",
                1,
                "job",
            ),
            Feature::Interview => (
                "Interview guide and practice",
                "Your answers, your profile, the job listing and who you will meet",
                1,
                "turn",
            ),
            Feature::Chat => (
                "Assistant chat and document edits",
                "Your message and the document or jobs it is about",
                2,
                "message",
            ),
            Feature::Reading => (
                "Reading resumes and job listings",
                "The resume or listing being read",
                2,
                "read",
            ),
            Feature::Email => (
                "Email labels, reply drafts, interview steps and interviewers",
                "The employer's emails, the job listing and your profile",
                1,
                "email",
            ),
        };
        FeatureInfo {
            feature: self,
            label,
            sends,
            credits,
            per,
        }
    }
}

/// The AI choice, made once in setup and kept in Settings, AI. Setup and Settings write the same
/// value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(default)]
pub struct AiSettings {
    pub engine: Engine,
    /// The person has seen and accepted the cloud consent dialog. Cloud is never used without it.
    pub consented: bool,
    /// Replace the phone number and home address with placeholders before anything is sent, and
    /// put them back in the answer.
    pub hide_contact: bool,
    /// Features that use the cloud when `engine` is cloud. The rest stay on this computer.
    pub cloud_features: Vec<Feature>,
    /// The setup step has been answered.
    pub chosen: bool,
}

impl Default for AiSettings {
    fn default() -> Self {
        Self {
            engine: Engine::Local,
            consented: false,
            hide_contact: true,
            // Scoring and email labels run in the background on every job and message, so they
            // stay local unless the person turns them on; the writing is where the cloud shines.
            cloud_features: vec![
                Feature::Tailor,
                Feature::CoverLetter,
                Feature::Interview,
                Feature::Chat,
                Feature::Reading,
            ],
            chosen: false,
        }
    }
}

impl AiSettings {
    pub const SETTING_KEY: &'static str = "ai.settings";

    /// Read the stored JSON; anything unreadable is the default (local).
    pub fn parse(stored: Option<&str>) -> Self {
        stored
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or_default()
    }

    /// Whether this feature should be sent to the cloud, before any credit or network check.
    pub fn wants_cloud(&self, feature: Feature) -> bool {
        self.engine == Engine::Cloud && self.consented && self.cloud_features.contains(&feature)
    }
}

/// Credits this month, as the service reports them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Credits {
    pub used: u32,
    pub limit: u32,
    /// Null for a trial: the grant is for life, not for a month.
    #[serde(default)]
    pub resets_at: Option<String>,
}

/// Why an answer came from this computer although the cloud was chosen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum Fallback {
    /// `402 CREDITS`: this month's credits are used up.
    Credits,
    /// `402 NO_PLAN`: no Turtle AI plan and the trial credits are used.
    NoPlan,
    /// `429`: too many requests at once.
    Busy,
    /// `503`, a network error or a timeout.
    Unreachable,
    /// `403 LICENCE`: the service doesn't accept the activated licence.
    Licence,
    /// `413 TOO_LARGE`.
    TooLarge,
    /// Anything else the service refused.
    Refused,
}

impl Fallback {
    /// Why the cloud didn't answer, in one plain sentence.
    pub fn reason(self, resets_at: Option<&str>) -> String {
        let when = resets_at
            .and_then(|r| r.parse::<DateTime<Utc>>().ok())
            .map(|d| d.format("%-d %b").to_string());
        match self {
            Fallback::Credits => match when {
                Some(d) => format!("Cloud credits are used up until {d}."),
                None => "Cloud credits are used up for this month.".into(),
            },
            Fallback::NoPlan => {
                "Your free cloud credits are used. Add Turtle AI in Settings, AI to keep using the cloud."
                    .into()
            }
            Fallback::Busy => "Turtle AI cloud is busy right now.".into(),
            Fallback::Unreachable => "Turtle AI cloud isn't reachable.".into(),
            Fallback::Licence => {
                "Turtle AI cloud needs an activated CeeVee license on this computer.".into()
            }
            Fallback::TooLarge => "That was too long to send to the cloud.".into(),
            Fallback::Refused => "Turtle AI cloud couldn't answer that.".into(),
        }
    }

    /// The banner under an answer that came from this computer instead.
    pub fn message(self, resets_at: Option<&str>) -> String {
        format!(
            "{} Answered on this computer instead.",
            self.reason(resets_at)
        )
    }
}

/// What went wrong with a cloud call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CloudError {
    /// Answer locally instead.
    Fallback(Fallback),
    /// `401 TOKEN`: get a new session and try once more.
    Reauth,
    Cancelled,
}

/// Map an error response to what the app does about it (`ai/README.md`, Credits and limits).
pub fn classify(status: u16, body: &str) -> CloudError {
    let code = serde_json::from_str::<serde_json::Value>(body)
        .ok()
        .and_then(|v| v["error_code"].as_str().map(str::to_owned))
        .unwrap_or_default();
    let f = match (status, code.as_str()) {
        (401, "TOKEN") => return CloudError::Reauth,
        (402, "NO_PLAN") => Fallback::NoPlan,
        (402, _) => Fallback::Credits,
        (429, _) => Fallback::Busy,
        (403, _) => Fallback::Licence,
        (413, _) => Fallback::TooLarge,
        (500..=599, _) => Fallback::Unreachable,
        _ => Fallback::Refused,
    };
    CloudError::Fallback(f)
}

/// The first moment of next month, UTC: when credits reset if the service didn't say.
pub fn next_month_start(now: DateTime<Utc>) -> DateTime<Utc> {
    let (y, m) = if now.month() == 12 {
        (now.year() + 1, 1)
    } else {
        (now.year(), now.month() + 1)
    };
    Utc.with_ymd_and_hms(y, m, 1, 0, 0, 0)
        .single()
        .unwrap_or(now)
}

#[cfg(test)]
mod tests;
