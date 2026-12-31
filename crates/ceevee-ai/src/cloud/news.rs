//! Recent news about a company, from Turtlebox's news lookup (`POST /v1/company-news`). Only the
//! company's name and website are sent. It needs no plan and uses no credits, so nothing here
//! touches the state of Turtle AI cloud.

use std::time::Duration;

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use specta::Type;

use super::client::{read_json, CloudClient};

/// Grouping the articles takes a while, so CeeVee asks again until it is ready.
const PATIENCE: Duration = Duration::from_secs(180);
/// How many answers in a row may go missing before giving up.
const MISSES: u64 = 3;
const LONGEST_REST: u64 = 15;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "snake_case")]
pub enum NewsKind {
    Product,
    Growth,
    Money,
    People,
    Layoffs,
    Legal,
    #[default]
    #[serde(other)]
    Other,
}

/// One article a story was read in.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct Article {
    pub title: String,
    pub outlet: String,
    pub url: String,
    /// `YYYY-MM-DD`, or empty.
    pub date: String,
}

/// Something that happened, told once however many articles told it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct NewsStory {
    pub headline: String,
    pub summary: String,
    pub date: String,
    pub kind: NewsKind,
    pub sources: Vec<Article>,
}

#[derive(Deserialize)]
struct Reply {
    status: String,
    #[serde(default)]
    retry_after: u64,
    #[serde(default)]
    stories: Vec<NewsStory>,
}

#[derive(Deserialize, Default)]
struct Refusal {
    #[serde(default)]
    error_code: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NewsError {
    /// This computer, or everyone together, has asked enough for today.
    Limit,
    /// The service is switched off or did not manage it this time.
    NotNow,
    Unreachable,
    Refused,
}

impl std::fmt::Display for NewsError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Limit => "That is all the company news for today. Try again tomorrow.",
            Self::NotNow => "Company news is not available right now. Try again later.",
            Self::Unreachable => {
                "CeeVee could not reach the news service. Check your internet connection."
            }
            Self::Refused => "The news service did not accept the request.",
        })
    }
}
impl std::error::Error for NewsError {}

impl CloudClient {
    /// Recent stories about a company, newest and most useful first. Empty when there are none.
    pub async fn company_news(
        &self,
        name: &str,
        website: &str,
    ) -> Result<Vec<NewsStory>, NewsError> {
        let mut body = serde_json::json!({ "name": name.trim() });
        if !website.is_empty() {
            body["website"] = website.into();
        }
        body["request_id"] = self.request_id(&body.to_string()).into();
        // Asking again with the same body is free, so it must not change.
        let body = body.to_string();
        let started = tokio::time::Instant::now();
        let (mut under_way, mut misses) = (false, 0);
        loop {
            let sent = self.send_news(body.clone()).await;
            // One missed answer does not end a lookup that may still be running.
            let missed = match &sent {
                Ok(res) => matches!(res.status().as_u16(), 502 | 504),
                Err(_) => under_way,
            };
            if missed && misses < MISSES {
                misses += 1;
                tokio::time::sleep(Duration::from_secs(2 * misses)).await;
                continue;
            }
            let res = sent?;
            let status = res.status().as_u16();
            if !res.status().is_success() {
                let code = read_json::<Refusal>(res).await.unwrap_or_default();
                return Err(match (status, code.error_code.as_str()) {
                    (429, "NEWS_LIMIT") => NewsError::Limit,
                    (429 | 500..=599, _) => NewsError::NotNow,
                    _ => NewsError::Refused,
                });
            }
            let reply: Reply = read_json(res).await.ok_or(NewsError::NotNow)?;
            if reply.status == "ready" {
                return Ok(reply.stories);
            }
            (under_way, misses) = (true, 0);
            let rest = Duration::from_secs(reply.retry_after.clamp(1, LONGEST_REST));
            if started.elapsed() + rest > PATIENCE {
                return Err(NewsError::NotNow);
            }
            tokio::time::sleep(rest).await;
        }
    }

    async fn send_news(&self, body: String) -> Result<reqwest::Response, NewsError> {
        let mut req = self
            .http
            .post(format!("{}/v1/company-news", self.base))
            .timeout(Duration::from_secs(40))
            .header("content-type", "application/json");
        for (k, v) in self.headers(&body) {
            req = req.header(k, v);
        }
        let sent = req.body(body).send().await;
        sent.map_err(|_| NewsError::Unreachable)
    }

    /// A new id for each lookup, in the form of a UUID. The signature covers the time and never
    /// repeats, so neither does this.
    fn request_id(&self, about: &str) -> String {
        let signed: String = self.headers(about).into_iter().map(|h| h.1).collect();
        let hash: String = Sha256::digest(signed.as_bytes())
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        format!(
            "{}-{}-{}-{}-{}",
            &hash[..8],
            &hash[8..12],
            &hash[12..16],
            &hash[16..20],
            &hash[20..32]
        )
    }
}
