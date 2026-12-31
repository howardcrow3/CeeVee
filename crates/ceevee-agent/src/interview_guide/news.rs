//! Recent news about the company, for the guide. Turtlebox's news lookup groups the articles into
//! stories; the model adds one line on how to bring each up. Only the company's name and website
//! leave this computer. Nothing is looked up until the person has asked for it once.

use std::future::Future;
use std::pin::Pin;

use ceevee_ai::cloud::news::{NewsError, NewsStory};
use ceevee_ai::cloud::CloudClient;
use ceevee_ai::task::{run, INTERVIEW_NEWS};
use ceevee_ai::{ModelWorker, Priority};
use ceevee_core::{Error, Result};
use ceevee_db::Db;
use ceevee_docs::fact_guard;
use ceevee_search::tracking;
use serde::{Deserialize, Serialize};
use specta::Type;

use super::{coming, days_between, load, save, Facts};

/// Whether CeeVee looks for news by itself: `on` or `off`, and nothing until the person chose.
const SETTING: &str = "company_news";

/// Where the stories come from.
pub trait NewsSource: Send + Sync {
    fn stories<'a>(
        &'a self,
        name: &'a str,
        website: &'a str,
    ) -> Pin<Box<dyn Future<Output = std::result::Result<Vec<NewsStory>, NewsError>> + Send + 'a>>;
}
impl NewsSource for CloudClient {
    fn stories<'a>(
        &'a self,
        name: &'a str,
        website: &'a str,
    ) -> Pin<Box<dyn Future<Output = std::result::Result<Vec<NewsStory>, NewsError>> + Send + 'a>>
    {
        Box::pin(self.company_news(name, website))
    }
}

/// A story with how to bring it up.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, Type)]
pub struct NewsItem {
    pub story: NewsStory,
    /// Empty when nothing sound was written.
    pub say: String,
}

/// The news as it is kept in the guide.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct News {
    pub items: Vec<NewsItem>,
    /// The person's own day the news was last looked up, or empty.
    pub looked_on: String,
    /// What was looked up.
    pub company: String,
    pub site: String,
    /// The person pressed the button for this guide.
    pub asked: bool,
}

impl News {
    /// The news is about this company, not one the person has since corrected. A website that
    /// could not be read this time does not count as another one.
    fn is_about(&self, company: &str, site: &str) -> bool {
        self.company == company && (site.is_empty() || self.site.is_empty() || self.site == site)
    }
}

/// The news as the screen shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Type)]
pub struct NewsView {
    pub items: Vec<NewsItem>,
    /// `YYYY-MM-DD`, or empty when nothing was looked up yet.
    pub looked_on: String,
    /// CeeVee looks for news before every interview. Nothing until the person chose.
    pub always: Option<bool>,
}

pub(super) async fn view(db: &Db, news: News, company: &str, site: &str) -> Result<NewsView> {
    let always = always(db).await?;
    if !news.is_about(company, site) {
        return Ok(NewsView {
            always,
            ..NewsView::default()
        });
    }
    Ok(NewsView {
        items: news.items,
        looked_on: news.looked_on,
        always,
    })
}

pub async fn always(db: &Db) -> Result<Option<bool>> {
    Ok(db.get_setting(SETTING).await?.map(|v| v == "on"))
}

pub async fn set_always(db: &Db, on: bool) -> Result<()> {
    db.set_setting(SETTING, if on { "on" } else { "off" }).await
}

/// Guides whose news CeeVee should look up by itself: once when the guide is ready, once more the
/// day before the interview, and when the company was corrected. A company known only from an
/// email is looked up only after the person asked for it. `today` is the person's own day.
pub async fn due(db: &Db, today: &str) -> Result<Vec<i64>> {
    if always(db).await? != Some(true) {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for (_, at, a) in coming(db, today).await? {
        let Some((guide, had, _)) = load(db, a.id).await? else {
            continue;
        };
        // The company's website is found when the part about it is written.
        let (origin, _, _) = tracking::provenance(db, a.id, &a.created_at).await;
        if had.about.is_empty() || (origin == "email" && !guide.news.asked) {
            continue;
        }
        let company = Facts::read(db, a.id).await?.company;
        let news = &guide.news;
        let old = days_between(&news.looked_on, &at).is_some_and(|d| d > 1)
            && days_between(today, &at).is_some_and(|d| d <= 1);
        let never = news.looked_on.is_empty();
        if !company.is_empty() && (never || old || !news.is_about(&company, &guide.about.site)) {
            out.push(a.id);
        }
    }
    Ok(out)
}

#[derive(Deserialize)]
struct Written {
    lines: Vec<Line>,
}
#[derive(Deserialize)]
struct Line {
    story: i64,
    say: String,
}

/// Look up the news for a guide and keep it. What was there stays when the lookup fails. The
/// stories are kept without a line on how to bring them up when no model can write one.
pub async fn look_up(
    db: &Db,
    worker: Option<&ModelWorker>,
    source: &dyn NewsSource,
    id: i64,
    asked: bool,
    today: &str,
) -> Result<()> {
    let facts = Facts::read(db, id).await?;
    let (mut guide, had, made_at) = load(db, id)
        .await?
        .ok_or_else(|| Error::Invalid("Make the guide first.".into()))?;
    if facts.company.is_empty() {
        return Err(Error::Invalid("CeeVee does not know the company.".into()));
    }
    let site = guide.about.site.clone();
    let stories: Vec<NewsStory> = source
        .stories(&facts.company, &site)
        .await
        .map_err(|e| Error::Other(e.to_string()))?
        .into_iter()
        .filter(|s| !s.headline.trim().is_empty() && s.sources.iter().any(|a| is_link(&a.url)))
        .collect();
    let says = match worker {
        Some(w) if !stories.is_empty() => write_lines(w, asked, &facts.posting, &stories).await,
        _ => Vec::new(),
    };
    let mut items: Vec<NewsItem> = stories
        .into_iter()
        .map(|mut story| {
            story.sources.retain(|a| is_link(&a.url));
            NewsItem {
                story,
                say: String::new(),
            }
        })
        .collect();
    for (n, say) in says {
        items[n].say = say;
    }
    guide.news = News {
        items,
        looked_on: today.to_string(),
        company: facts.company,
        site,
        asked: asked || guide.news.asked,
    };
    save(db, id, &guide, &had, &made_at).await
}

fn is_link(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// How to bring up each story, by its place in the list. A line that says something the story and
/// the posting do not is left out.
async fn write_lines(
    worker: &ModelWorker,
    asked: bool,
    posting: &str,
    stories: &[NewsStory],
) -> Vec<(usize, String)> {
    let texts: Vec<String> = stories
        .iter()
        .enumerate()
        .map(|(n, s)| {
            let kind = serde_json::to_value(s.kind).unwrap_or_default();
            let kind = kind.as_str().unwrap_or("other");
            let (h, d, t) = (&s.headline, &s.date, &s.summary);
            format!("{}. {h} ({kind}, {d}): {t}", n + 1)
        })
        .collect();
    let list = texts.join("\n");
    let vars = [("stories", list.as_str()), ("posting", posting)];
    let priority = if asked {
        Priority::Interactive
    } else {
        Priority::Background
    };
    let written = match run::<Written>(worker, &INTERVIEW_NEWS, &vars, priority).await {
        Ok(out) => out.value.lines,
        Err(e) => {
            tracing::warn!("no lines for the company news: {e}");
            return Vec::new();
        }
    };
    let mut out: Vec<(usize, String)> = Vec::new();
    for l in written {
        let say = l.say.trim();
        let Some(n) = usize::try_from(l.story - 1)
            .ok()
            .filter(|n| *n < texts.len())
        else {
            continue;
        };
        let sound = fact_guard::check(say, &[&texts[n], posting]).is_empty();
        if !say.is_empty() && sound && !out.iter().any(|(o, _)| *o == n) {
            out.push((n, say.to_string()));
        }
    }
    out
}
