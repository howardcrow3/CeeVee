//! Job sites that CeeVee searches through their own connectors (Dice, ZipRecruiter, Indeed): which
//! are on, and signing in to the ones that ask for it.
//!
//! The person types their password on the site's own page in their browser; CeeVee keeps only the
//! tokens, in the operating system's keychain, never in the database.

use std::sync::Arc;

use ceevee_db::Db;
use ceevee_google::mcp_oauth;
use ceevee_mail::secrets::{Keychain, SecretStore};
use ceevee_search::connectors::{self, Auth, Site};
use ceevee_search::remote_feeds::{self, Feed};
use ceevee_search::sources::HttpFetcher;
use serde::{Deserialize, Serialize};
use specta::Type;
use tauri::AppHandle;

use crate::license_cmd::{require_write, Service};

#[derive(Debug, Clone, Serialize, Type)]
pub struct JobSiteLine {
    /// The stable name used in commands, such as `indeed`.
    pub source: String,
    pub name: String,
    pub on: bool,
    pub needs_sign_in: bool,
    pub signed_in: bool,
}

#[derive(Default)]
pub struct JobSiteSignIn(std::sync::Mutex<Option<Arc<tokio::sync::Notify>>>);

/// What is kept in the keychain for a signed-in site.
#[derive(Serialize, Deserialize)]
struct Saved {
    client_id: String,
    refresh_token: Option<String>,
    access_token: String,
    /// Unix seconds when the access token stops working.
    expires_at: u64,
}

fn key(site: Site) -> String {
    format!("jobsite:{}", site.source())
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn load(site: Site) -> Option<Saved> {
    serde_json::from_str(&Keychain.get(&key(site))?).ok()
}

fn store(site: Site, s: &Saved) -> Result<(), String> {
    let text = serde_json::to_string(s).map_err(|e| e.to_string())?;
    Keychain.set(&key(site), &text)
}

/// Before everything is deleted: forget the sign-in to every job site.
pub fn sign_out_everywhere(secrets: &dyn SecretStore) {
    for site in connectors::SITES {
        secrets.delete(&key(site));
    }
}

fn find(source: &str) -> Result<Site, String> {
    Site::parse(source).ok_or_else(|| format!("CeeVee does not know a job site called {source}."))
}

async fn line(db: &Db, site: Site) -> Result<JobSiteLine, String> {
    Ok(JobSiteLine {
        source: site.source().into(),
        name: site.name().into(),
        on: connectors::is_enabled(db, site)
            .await
            .map_err(|e| e.to_string())?,
        needs_sign_in: site.auth() == Auth::SignIn,
        signed_in: site.auth() == Auth::SignIn && load(site).is_some(),
    })
}

/// A search fetcher that carries the access token of every signed-in site, refreshed when it is
/// about to run out. A site whose sign-in no longer works is signed out here.
pub async fn fetcher_with_tokens() -> ceevee_core::Result<HttpFetcher> {
    let mut fetcher = HttpFetcher::new()?;
    for site in connectors::SITES {
        if site.auth() != Auth::SignIn {
            continue;
        }
        let Some(mut saved) = load(site) else {
            continue;
        };
        if saved.expires_at <= now_secs() + 120 {
            let Some(rt) = saved.refresh_token.clone() else {
                Keychain.delete(&key(site));
                continue;
            };
            let refreshed = async {
                let d = mcp_oauth::discover(site.endpoint()).await?;
                mcp_oauth::refresh(&d, &saved.client_id, &rt).await
            }
            .await;
            match refreshed {
                Ok((access, new_rt, secs)) => {
                    saved.access_token = access;
                    saved.refresh_token = new_rt.or(Some(rt));
                    saved.expires_at = now_secs() + secs.max(60);
                    if let Err(e) = store(site, &saved) {
                        tracing::warn!("could not save the {} sign-in: {e}", site.name());
                    }
                }
                Err(e) => {
                    tracing::warn!("{} sign-in no longer works: {e}", site.name());
                    if e.to_string().contains("invalid_grant") {
                        Keychain.delete(&key(site));
                    }
                    continue;
                }
            }
        }
        fetcher = fetcher.with_bearer(site.endpoint(), &saved.access_token);
    }
    Ok(fetcher)
}

async fn feed_line(db: &Db, feed: Feed) -> Result<JobSiteLine, String> {
    Ok(JobSiteLine {
        source: feed.source().into(),
        name: feed.name().into(),
        on: remote_feeds::is_enabled(db, feed)
            .await
            .map_err(|e| e.to_string())?,
        needs_sign_in: false,
        signed_in: false,
    })
}

/// Every connector job site, whether it is searched, and whether you are signed in to it.
#[tauri::command]
#[specta::specta]
pub async fn list_job_sites(db: tauri::State<'_, Db>) -> Result<Vec<JobSiteLine>, String> {
    let mut out = Vec::new();
    for site in connectors::SITES {
        out.push(line(&db, site).await?);
    }
    for feed in remote_feeds::FEEDS {
        out.push(feed_line(&db, feed).await?);
    }
    Ok(out)
}

/// Turn searching a job site on or off.
#[tauri::command]
#[specta::specta]
pub async fn set_job_site_on(
    lic: tauri::State<'_, Arc<Service>>,
    db: tauri::State<'_, Db>,
    source: String,
    on: bool,
) -> Result<(), String> {
    require_write(&lic).await?;
    if let Some(feed) = Feed::parse(&source) {
        return remote_feeds::set_enabled(&db, feed, on)
            .await
            .map_err(|e| e.to_string());
    }
    connectors::set_enabled(&db, find(&source)?, on)
        .await
        .map_err(|e| e.to_string())
}

/// Sign in to a job site on its own page in your browser. CeeVee keeps only the tokens.
#[tauri::command]
#[specta::specta]
pub async fn connect_job_site(
    lic: tauri::State<'_, Arc<Service>>,
    app: AppHandle,
    db: tauri::State<'_, Db>,
    pending: tauri::State<'_, JobSiteSignIn>,
    source: String,
) -> Result<JobSiteLine, String> {
    use tauri_plugin_opener::OpenerExt;
    require_write(&lic).await?;
    let site = find(&source)?;
    if site.auth() != Auth::SignIn {
        return Err(format!("{} needs no sign-in.", site.name()));
    }
    let cancel = Arc::new(tokio::sync::Notify::new());
    if let Some(old) = pending
        .0
        .lock()
        .ok()
        .and_then(|mut p| p.replace(cancel.clone()))
    {
        old.notify_one();
    }
    let result = async {
        let d = mcp_oauth::discover(site.endpoint())
            .await
            .map_err(|e| e.to_string())?;
        let opener = app.clone();
        let c = mcp_oauth::sign_in(
            &d,
            None,
            site.scopes(),
            site.name(),
            move |url| {
                if let Err(err) = opener.opener().open_url(url, None::<&str>) {
                    tracing::warn!("could not open the browser: {err}");
                }
            },
            &cancel,
            ceevee_google::oauth::SIGN_IN_WAIT,
        )
        .await
        .map_err(|e| e.to_string())?;
        store(
            site,
            &Saved {
                client_id: c.client_id,
                refresh_token: c.tokens.refresh_token,
                access_token: c.tokens.access_token,
                expires_at: now_secs() + c.tokens.expires_in.max(60),
            },
        )
    }
    .await;
    if let Ok(mut p) = pending.0.lock() {
        if p.as_ref().is_some_and(|c| Arc::ptr_eq(c, &cancel)) {
            *p = None;
        }
    }
    result?;
    line(&db, site).await
}

/// Stop a job site sign-in that is still waiting for the browser.
#[tauri::command]
#[specta::specta]
pub fn cancel_job_site_sign_in(pending: tauri::State<'_, JobSiteSignIn>) {
    if let Some(n) = pending.0.lock().ok().and_then(|mut p| p.take()) {
        n.notify_one();
    }
}

/// Forget the sign-in for a job site. CeeVee stops searching it until you sign in again.
#[tauri::command]
#[specta::specta]
pub async fn disconnect_job_site(
    lic: tauri::State<'_, Arc<Service>>,
    db: tauri::State<'_, Db>,
    source: String,
) -> Result<JobSiteLine, String> {
    require_write(&lic).await?;
    let site = find(&source)?;
    Keychain.delete(&key(site));
    line(&db, site).await
}

/// Whether CeeVee fills in and submits applications without asking each time. Off by default.
#[tauri::command]
#[specta::specta]
pub async fn get_auto_apply(db: tauri::State<'_, Db>) -> Result<bool, String> {
    Ok(crate::apply_tool::auto_apply(&db).await)
}

/// Turn automatic applying on or off. Even when on, CeeVee stops and hands the window back when a
/// required answer is missing, a sign-in page or CAPTCHA is in the way, or an answer such as pay
/// or work authorization deserves a look.
#[tauri::command]
#[specta::specta]
pub async fn set_auto_apply(
    lic: tauri::State<'_, Arc<Service>>,
    db: tauri::State<'_, Db>,
    on: bool,
) -> Result<(), String> {
    require_write(&lic).await?;
    crate::apply_tool::set_auto_apply(&db, on)
        .await
        .map_err(|e| e.to_string())
}
