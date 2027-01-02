//! The HTTP side of Turtle AI cloud: sessions, `/v1/task`, streaming `/v1/chat`, usage and health.
//! Shared by the model worker (through [`super::RoutedBackend`]) and the Settings commands.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use chrono::{DateTime, Utc};
use futures_util::StreamExt;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use specta::Type;

use super::redact::Redactor;
use super::{
    classify, next_month_start, AiSettings, CloudError, Credits, Fallback, Feature, APP_ID,
};

/// Signs a request body with this install's key: returns `(install id, signature)`, both hex,
/// over `"<app>.<install>.<timestamp>.<body>"`. The desktop app passes the feedback signer.
pub trait Signer: Send + Sync {
    fn sign(&self, timestamp: i64, body: &str) -> (String, String);
}

/// What the cloud needs to know from the rest of the app. The desktop app refreshes it when the
/// settings, the licence or the profile change.
#[derive(Debug, Clone, Default)]
pub struct CloudConfig {
    pub settings: AiSettings,
    /// The activated licence token (`license_state.license_blob`). Without it the session is the
    /// install's own free trial: 100 credits, once per install key.
    pub licence: Option<String>,
    /// Profile phone number and location, hidden when `settings.hide_contact` is on.
    pub phone: Option<String>,
    pub address: Option<String>,
    pub app_version: String,
    pub platform: String,
}

/// The most recent answer, for the banner under it.
#[derive(Debug, Clone, Serialize, Type)]
pub struct LastAnswer {
    /// True when Turtle AI cloud answered.
    pub cloud: bool,
    pub feature: Feature,
    /// Set when the cloud was chosen but this computer answered.
    pub fallback: Option<Fallback>,
    /// The banner text; empty when there is nothing to say.
    pub message: String,
    /// Credits the cloud answer used.
    pub credits: u32,
    /// What was sent, in words ("Your resume and the job listing"), for the receipt.
    pub sent: String,
    pub at: String,
}

/// What is known about the account, from the last session or answer.
#[derive(Debug, Clone, Default, Serialize, Type)]
pub struct CloudStatus {
    /// `turtle-ai`, `turtle-ai-ceevee` or `trial`.
    pub plan: Option<String>,
    pub credits: Option<Credits>,
    /// Credits ran out: until this time every request goes to this computer without asking.
    pub out_until: Option<String>,
    /// `402 NO_PLAN` was answered: no plan and the trial is used. Cleared by a good session.
    pub no_plan: bool,
    /// The most recent answer of any feature.
    pub last: Option<LastAnswer>,
    /// The most recent chat answer, for the line under it. Kept apart so a background task that
    /// finishes meanwhile (an email label, a job score) can't take its place.
    pub last_chat: Option<LastAnswer>,
}

struct Session {
    token: String,
    expires_at: DateTime<Utc>,
}

#[derive(Default)]
struct State {
    session: Option<Session>,
    status: CloudStatus,
    /// After the cloud didn't answer, requests stay local until this time instead of each one
    /// waiting for the same timeout.
    cool_until: Option<DateTime<Utc>>,
}

/// How long requests stay on this computer after the cloud was unreachable.
const COOLDOWN: chrono::TimeDelta = chrono::TimeDelta::minutes(2);

pub struct CloudClient {
    pub(super) base: String,
    /// For the Settings commands, on the app's runtime.
    pub(super) http: reqwest::Client,
    /// For answers, on the model worker's own runtime. A pooled connection is driven by the
    /// runtime that opened it, so the two must not share one client.
    worker_http: reqwest::Client,
    signer: Arc<dyn Signer>,
    config: RwLock<CloudConfig>,
    state: Mutex<State>,
    /// The last timestamp signed. Ed25519 signatures are deterministic and the service refuses a
    /// signature it has seen, so two identical requests in the same second must differ by time.
    last_ts: Mutex<i64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionReply {
    token: String,
    expires_at: String,
    plan: Option<String>,
    credits: Option<Credits>,
}

#[derive(Deserialize)]
struct Usage {
    credits: Option<u32>,
}

#[derive(Deserialize)]
struct TaskReply {
    text: String,
    usage: Option<Usage>,
    credits: Option<Credits>,
}

#[derive(Deserialize)]
struct UsageReply {
    plan: Option<String>,
    credits: Option<Credits>,
}

/// `GET /v1/health`.
#[derive(Debug, Clone, Serialize, Deserialize, Type)]
pub struct Health {
    pub ok: bool,
    /// `on`, `paid-only` or `off`.
    pub mode: String,
}

/// A finished cloud answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub text: String,
    pub credits: u32,
}

/// Run `fut`, giving up with `Cancelled` soon after `cancel` is set.
async fn until_cancelled<T>(
    cancel: &AtomicBool,
    fut: impl std::future::Future<Output = Result<T, CloudError>>,
) -> Result<T, CloudError> {
    let mut fut = std::pin::pin!(fut);
    loop {
        if cancel.load(Ordering::Relaxed) {
            return Err(CloudError::Cancelled);
        }
        tokio::select! {
            r = &mut fut => return r,
            () = tokio::time::sleep(Duration::from_millis(200)) => {}
        }
    }
}

pub(super) async fn read_json<T: serde::de::DeserializeOwned>(res: reqwest::Response) -> Option<T> {
    serde_json::from_str(&res.text().await.ok()?).ok()
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

impl CloudClient {
    pub fn new(base: impl Into<String>, signer: Arc<dyn Signer>) -> Self {
        let make = || {
            reqwest::Client::builder()
                .connect_timeout(Duration::from_secs(10))
                // Long writing on the larger model can take a minute; anything past this is
                // treated as unreachable and answered locally.
                .timeout(Duration::from_secs(150))
                .user_agent(concat!("CeeVee/", env!("CARGO_PKG_VERSION")))
                .build()
                .unwrap_or_default()
        };
        Self {
            base: base.into().trim_end_matches('/').to_owned(),
            http: make(),
            worker_http: make(),
            signer,
            config: RwLock::new(CloudConfig::default()),
            state: Mutex::new(State::default()),
            last_ts: Mutex::new(0),
        }
    }

    pub fn set_config(&self, c: CloudConfig) {
        let licence_changed = self
            .config
            .read()
            .map(|old| old.licence != c.licence)
            .unwrap_or(true);
        if let Ok(mut w) = self.config.write() {
            *w = c;
        }
        if licence_changed {
            let mut st = lock(&self.state);
            st.session = None;
            st.status.no_plan = false;
        }
    }

    pub fn config(&self) -> CloudConfig {
        self.config.read().map(|c| c.clone()).unwrap_or_default()
    }

    pub fn status(&self) -> CloudStatus {
        lock(&self.state).status.clone()
    }

    /// Where this feature's next request goes: `Ok(())` for the cloud, or the reason it stays on
    /// this computer although the cloud was chosen. `Err(None)` when the person chose local.
    pub fn decide(&self, feature: Feature, now: DateTime<Utc>) -> Result<(), Option<Fallback>> {
        let cfg = self.config();
        if !cfg.settings.wants_cloud(feature) {
            return Err(None);
        }
        let st = lock(&self.state);
        if st.status.no_plan {
            return Err(Some(Fallback::NoPlan));
        }
        if st.cool_until.is_some_and(|c| c > now) {
            return Err(Some(Fallback::Unreachable));
        }
        if let Some(until) = st
            .status
            .out_until
            .as_deref()
            .and_then(|u| u.parse::<DateTime<Utc>>().ok())
        {
            if until > now {
                return Err(Some(Fallback::Credits));
            }
        }
        Ok(())
    }

    /// Record who answered, for the banner and the receipt.
    pub fn record(&self, feature: Feature, cloud: bool, fallback: Option<Fallback>, credits: u32) {
        let mut st = lock(&self.state);
        let resets = st.status.credits.as_ref().and_then(|c| c.resets_at.clone());
        let message = fallback
            .map(|f| f.message(st.status.out_until.as_deref().or(resets.as_deref())))
            .unwrap_or_default();
        let answer = LastAnswer {
            cloud,
            feature,
            fallback,
            message,
            credits,
            sent: if cloud {
                feature.info().sends.to_owned()
            } else {
                String::new()
            },
            at: Utc::now().to_rfc3339(),
        };
        if feature == Feature::Chat {
            st.status.last_chat = Some(answer.clone());
        }
        st.status.last = Some(answer);
    }

    fn note_credits(&self, credits: Option<Credits>) {
        if let Some(c) = credits {
            let mut st = lock(&self.state);
            if c.used < c.limit {
                st.status.out_until = None;
            }
            st.status.credits = Some(c);
        }
    }

    pub(super) fn note_error(&self, e: &CloudError) {
        let mut st = lock(&self.state);
        match e {
            CloudError::Fallback(Fallback::Credits) => {
                let until = st
                    .status
                    .credits
                    .as_ref()
                    .and_then(|c| c.resets_at.clone())
                    .filter(|r| r.parse::<DateTime<Utc>>().is_ok_and(|d| d > Utc::now()))
                    .unwrap_or_else(|| next_month_start(Utc::now()).to_rfc3339());
                st.status.out_until = Some(until);
            }
            CloudError::Fallback(Fallback::NoPlan) => st.status.no_plan = true,
            CloudError::Reauth => st.session = None,
            _ => {}
        }
    }

    pub(super) fn headers(&self, body: &str) -> Vec<(&'static str, String)> {
        let now = Utc::now().timestamp();
        let ts = {
            let mut last = lock(&self.last_ts);
            *last = now.max(*last + 1);
            *last
        };
        let (install, sig) = self.signer.sign(ts, body);
        vec![
            ("x-ht-app", APP_ID.to_owned()),
            ("x-ht-install", install),
            ("x-ht-timestamp", ts.to_string()),
            ("x-ht-signature", sig),
        ]
    }

    async fn post(
        &self,
        http: &reqwest::Client,
        path: &str,
        body: String,
        token: Option<&str>,
    ) -> Result<reqwest::Response, CloudError> {
        let mut req = http
            .post(format!("{}{path}", self.base))
            .header("content-type", "application/json");
        for (k, v) in self.headers(&body) {
            req = req.header(k, v);
        }
        if let Some(t) = token {
            req = req.bearer_auth(t);
        }
        let res = req
            .body(body)
            .send()
            .await
            .map_err(|_| CloudError::Fallback(Fallback::Unreachable))?;
        if res.status().is_success() {
            return Ok(res);
        }
        let status = res.status().as_u16();
        let text = res.text().await.unwrap_or_default();
        let e = classify(status, &text);
        self.note_error(&e);
        Err(e)
    }

    /// `GET /v1/health`, unauthenticated.
    pub async fn health(&self) -> Option<Health> {
        let res = self
            .http
            .get(format!("{}/v1/health", self.base))
            .timeout(Duration::from_secs(8))
            .send()
            .await
            .ok()?;
        read_json::<Health>(res).await
    }

    /// A valid token, starting or renewing the session when it has less than 5 minutes left.
    async fn token(&self, http: &reqwest::Client) -> Result<String, CloudError> {
        {
            let st = lock(&self.state);
            if let Some(s) = &st.session {
                if s.expires_at - Utc::now() > chrono::Duration::minutes(5) {
                    return Ok(s.token.clone());
                }
            }
        }
        let cfg = self.config();
        // No licence yet (the 14-day trial): the service gives this install its own trial credits.
        let body = json!({
            "licence": cfg.licence,
            "appVersion": cfg.app_version,
            "platform": cfg.platform,
        })
        .to_string();
        let res = self
            .post(http, "/v1/session", body, None)
            .await
            .map_err(|e| {
                // A 401 on the session itself is a signature problem, not an expired token.
                if e == CloudError::Reauth {
                    CloudError::Fallback(Fallback::Refused)
                } else {
                    e
                }
            })?;
        let reply: SessionReply = read_json(res)
            .await
            .ok_or(CloudError::Fallback(Fallback::Unreachable))?;
        let expires_at = reply
            .expires_at
            .parse::<DateTime<Utc>>()
            .unwrap_or_else(|_| Utc::now() + chrono::Duration::minutes(55));
        let mut st = lock(&self.state);
        st.status.plan = reply.plan;
        st.status.no_plan = false;
        if let Some(c) = reply.credits {
            if c.used < c.limit {
                st.status.out_until = None;
            }
            st.status.credits = Some(c);
        }
        st.session = Some(Session {
            token: reply.token.clone(),
            expires_at,
        });
        Ok(reply.token)
    }

    /// Plan and credits for the Settings meter. Starts a session if needed.
    pub async fn refresh_usage(&self) -> Result<CloudStatus, Fallback> {
        let flat = |e: CloudError| match e {
            CloudError::Fallback(f) => f,
            _ => Fallback::Refused,
        };
        let token = self.token(&self.http).await.map_err(flat)?;
        let mut req = self.http.get(format!("{}/v1/usage", self.base));
        for (k, v) in self.headers("") {
            req = req.header(k, v);
        }
        let res = req
            .bearer_auth(token)
            .send()
            .await
            .map_err(|_| Fallback::Unreachable)?;
        if !res.status().is_success() {
            let status = res.status().as_u16();
            let e = classify(status, &res.text().await.unwrap_or_default());
            self.note_error(&e);
            return Err(flat(e));
        }
        if let Some(u) = read_json::<UsageReply>(res).await {
            if u.plan.is_some() {
                lock(&self.state).status.plan = u.plan;
            }
            self.note_credits(u.credits);
        }
        lock(&self.state).cool_until = None;
        Ok(self.status())
    }

    /// Answer one request in the cloud. A task with a schema goes to `/v1/task`; anything else is
    /// sent to `/v1/chat` as one user message. Contact details are hidden first and restored in
    /// the answer when the setting is on. A `401 TOKEN` gets one retry with a fresh session.
    /// `on_token` gets the whole answer once it is complete, never a half-answer from a stream
    /// that broke or was retried. Cancelling stops waiting within a fifth of a second.
    pub async fn answer(
        &self,
        task: Option<&str>,
        prompt: &str,
        schema: Option<&Value>,
        cancel: &AtomicBool,
        on_token: &mut (dyn FnMut(&str) + Send),
    ) -> Result<Answer, CloudError> {
        let result = until_cancelled(cancel, self.attempt(task, prompt, schema)).await;
        match &result {
            Ok(_) => lock(&self.state).cool_until = None,
            Err(CloudError::Fallback(Fallback::Unreachable)) => {
                lock(&self.state).cool_until = Some(Utc::now() + COOLDOWN);
            }
            Err(_) => {}
        }
        let a = result?;
        on_token(&a.text);
        Ok(a)
    }

    async fn attempt(
        &self,
        task: Option<&str>,
        prompt: &str,
        schema: Option<&Value>,
    ) -> Result<Answer, CloudError> {
        let http = &self.worker_http;
        let cfg = self.config();
        let redactor = if cfg.settings.hide_contact {
            Redactor::for_text(prompt, cfg.phone.as_deref(), cfg.address.as_deref())
        } else {
            Redactor::default()
        };
        let prompt = redactor.hide(prompt);
        let mut retried = false;
        loop {
            let token = self.token(http).await?;
            let result = match schema {
                Some(s) => self.task(http, &token, task, &prompt, s).await,
                None => self.chat(http, &token, task, &prompt).await,
            };
            match result {
                Err(CloudError::Reauth) if !retried => retried = true,
                Err(CloudError::Reauth) => return Err(CloudError::Fallback(Fallback::Refused)),
                Err(e) => return Err(e),
                Ok(mut a) => {
                    a.text = redactor.restore(&a.text);
                    return Ok(a);
                }
            }
        }
    }

    async fn task(
        &self,
        http: &reqwest::Client,
        token: &str,
        task: Option<&str>,
        prompt: &str,
        schema: &Value,
    ) -> Result<Answer, CloudError> {
        let body = json!({
            "task": Feature::cloud_task(task),
            "prompt": prompt,
            "schema": schema,
            "quality": "standard",
        })
        .to_string();
        let res = self.post(http, "/v1/task", body, Some(token)).await?;
        let reply: TaskReply = read_json(res)
            .await
            .ok_or(CloudError::Fallback(Fallback::Unreachable))?;
        self.note_credits(reply.credits);
        Ok(Answer {
            text: reply.text,
            credits: reply.usage.and_then(|u| u.credits).unwrap_or(0),
        })
    }

    async fn chat(
        &self,
        http: &reqwest::Client,
        token: &str,
        task: Option<&str>,
        prompt: &str,
    ) -> Result<Answer, CloudError> {
        let body = json!({
            "task": Feature::cloud_task(task),
            "messages": [{ "role": "user", "content": prompt }],
            "quality": "standard",
        })
        .to_string();
        let res = self.post(http, "/v1/chat", body, Some(token)).await?;
        let mut stream = res.bytes_stream();
        let mut buf: Vec<u8> = Vec::new();
        let mut text = String::new();
        let mut done: Option<Value> = None;
        let mut handle = |line: &[u8], text: &mut String| -> Result<bool, CloudError> {
            let line = String::from_utf8_lossy(line);
            let line = line.trim();
            if line.is_empty() {
                return Ok(false);
            }
            let v: Value = serde_json::from_str(line)
                .map_err(|_| CloudError::Fallback(Fallback::Unreachable))?;
            match v["type"].as_str() {
                Some("delta") => {
                    let piece = v["text"].as_str().unwrap_or_default();
                    text.push_str(piece);
                    Ok(false)
                }
                Some("done") => {
                    done = Some(v);
                    Ok(true)
                }
                Some("error") => {
                    let code = v["error_code"].as_str().unwrap_or_default();
                    let status = match code {
                        "CREDITS" | "NO_PLAN" => 402,
                        "RATE" => 429,
                        "TOKEN" => 401,
                        _ => 503,
                    };
                    let e = classify(status, &v.to_string());
                    Err(e)
                }
                _ => Ok(false),
            }
        };
        let mut finished = false;
        while let Some(chunk) = stream.next().await {
            let chunk = chunk.map_err(|_| CloudError::Fallback(Fallback::Unreachable))?;
            buf.extend_from_slice(&chunk);
            while let Some(nl) = buf.iter().position(|b| *b == b'\n') {
                let line: Vec<u8> = buf.drain(..=nl).collect();
                let r = handle(&line, &mut text);
                if let Err(e) = &r {
                    self.note_error(e);
                }
                finished = r?;
                if finished {
                    break;
                }
            }
            if finished {
                break;
            }
        }
        if !finished && !buf.is_empty() {
            let r = handle(&buf, &mut text);
            if let Err(e) = &r {
                self.note_error(e);
            }
            finished = r?;
        }
        let Some(done) = done.filter(|_| finished) else {
            // The stream ended without "done": the answer may be cut short.
            return Err(CloudError::Fallback(Fallback::Unreachable));
        };
        self.note_credits(serde_json::from_value(done["credits"].clone()).ok());
        Ok(Answer {
            text,
            credits: done["usage"]["credits"]
                .as_u64()
                .and_then(|c| u32::try_from(c).ok())
                .unwrap_or(0),
        })
    }
}
