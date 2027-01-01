//! In-app updates: check the signed manifest and install on request. The
//! public key and endpoint live in `tauri.conf.json`; update files are signed
//! at release time with the private updater key.
//!
//! CeeVee checks on its own shortly after it starts and then every few hours
//! for as long as it runs, also while the window is hidden in the tray. The
//! window shows a banner for what the last check found (`pending_update`), so a
//! new release is seen without pressing "Check for updates" in About.

#![cfg_attr(feature = "appstore", allow(dead_code, unused_imports))]

use std::sync::Mutex;
use std::time::{Duration, SystemTime};

use serde::Serialize;
use specta::Type;
use tauri::AppHandle;
#[cfg(not(feature = "appstore"))]
use tauri_plugin_updater::UpdaterExt;

/// First automatic check this long after start, once the network is likely up after a login.
const FIRST: Duration = Duration::from_secs(30);
/// How often to look at the clock. Wall-clock time is compared, so a computer that slept
/// through a whole interval checks within this long of waking.
const TICK: Duration = Duration::from_secs(5 * 60);
/// After a check that worked.
const EVERY: Duration = Duration::from_secs(4 * 3600);
/// After a check that failed (offline, server unreachable).
const RETRY: Duration = Duration::from_secs(15 * 60);

/// What the last check that worked found.
static PENDING: Mutex<Option<UpdateInfo>> = Mutex::new(None);

#[derive(Debug, Default, Clone, Copy)]
struct Schedule {
    last_try: Option<SystemTime>,
    last_failed: bool,
}

impl Schedule {
    fn due(&self, now: SystemTime) -> bool {
        let Some(last) = self.last_try else {
            return true;
        };
        let wait = if self.last_failed { RETRY } else { EVERY };
        // A clock set back since the last check reads as "due", so a wrong clock never stops checks.
        now.duration_since(last).map(|d| d >= wait).unwrap_or(true)
    }

    fn record(&mut self, now: SystemTime, ok: bool) {
        self.last_try = Some(now);
        self.last_failed = !ok;
    }
}

/// Start the automatic checks. Release builds only: a development build has
/// no published feed to compare against.
#[cfg(not(feature = "appstore"))]
pub fn start(app: &tauri::App) {
    if cfg!(debug_assertions) {
        return;
    }
    let handle = app.handle().clone();
    std::thread::spawn(move || {
        std::thread::sleep(FIRST);
        let mut schedule = Schedule::default();
        loop {
            let now = SystemTime::now();
            if schedule.due(now) {
                let result = tauri::async_runtime::block_on(check_for_update(handle.clone()));
                if let Err(e) = &result {
                    tracing::info!("automatic update check: {e}");
                }
                schedule.record(now, result.is_ok());
            }
            std::thread::sleep(TICK);
        }
    });
}

/// The update the last check found, if any, for the banner. Needs no network.
#[tauri::command]
#[specta::specta]
pub fn pending_update() -> Option<UpdateInfo> {
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

#[derive(Debug, Clone, Serialize, Type)]
pub struct UpdateInfo {
    pub version: String,
    pub notes: Option<String>,
}

#[cfg(feature = "appstore")]
#[tauri::command]
#[specta::specta]
pub async fn check_for_update(_app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    Ok(None) // The App Store delivers updates.
}

/// Ask the update server whether a newer version exists.
#[cfg(not(feature = "appstore"))]
#[tauri::command]
#[specta::specta]
pub async fn check_for_update(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    let update = match app.updater().map_err(|e| e.to_string())?.check().await {
        Ok(update) => update,
        // The server answered but has no update feed (404, no release yet): up to date.
        Err(tauri_plugin_updater::Error::ReleaseNotFound) => None,
        // No answer at all. Tell "you are offline" apart from "our update server
        // is not up yet" by trying the main site, which is always published.
        Err(tauri_plugin_updater::Error::Reqwest(e)) => {
            tracing::warn!("update check could not reach the server: {e}");
            return Err(if site_reachable().await {
                "No updates are published yet. This build can't check for updates until the first release is out."
            } else {
                "Couldn't reach the update server. Check your internet connection and try again."
            }
            .into());
        }
        Err(e) => return Err(e.to_string()),
    };
    let info = update.map(|u| UpdateInfo {
        version: u.version.clone(),
        notes: u.body.clone(),
    });
    *PENDING.lock().unwrap_or_else(|e| e.into_inner()) = info.clone();
    Ok(info)
}

/// True when the main website answers, so a failed update check is not the user's connection.
async fn site_reachable() -> bool {
    let Ok(client) = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(5))
        .build()
    else {
        return false;
    };
    client
        .head("https://turtlebox.studio/")
        .send()
        .await
        .is_ok()
}

#[cfg(feature = "appstore")]
#[tauri::command]
#[specta::specta]
pub async fn install_update(_app: AppHandle) -> Result<(), String> {
    Ok(()) // The App Store installs updates.
}

/// Download, verify (signature) and install the newest version, then restart.
#[cfg(not(feature = "appstore"))]
#[tauri::command]
#[specta::specta]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let Some(update) = app
        .updater()
        .map_err(|e| e.to_string())?
        .check()
        .await
        .map_err(|e| e.to_string())?
    else {
        return Ok(());
    };
    update
        .download_and_install(|_, _| {}, || {})
        .await
        .map_err(|e| e.to_string())?;
    app.restart()
}

#[cfg(test)]
mod schedule_tests {
    use super::*;
    const H: u64 = 3600;
    fn at(secs: u64) -> SystemTime {
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_800_000_000 + secs)
    }

    #[test]
    fn first_check_is_due_at_once() {
        assert!(Schedule::default().due(at(0)));
    }

    #[test]
    fn good_check_waits_four_hours() {
        let mut s = Schedule::default();
        s.record(at(0), true);
        assert!(!s.due(at(4 * H - 1)));
        assert!(s.due(at(4 * H)));
    }

    #[test]
    fn failed_check_is_retried_soon() {
        let mut s = Schedule::default();
        s.record(at(0), false);
        assert!(!s.due(at(14 * 60)));
        assert!(s.due(at(15 * 60)));
    }

    #[test]
    fn computer_that_slept_checks_on_waking() {
        let mut s = Schedule::default();
        s.record(at(0), true);
        assert!(s.due(at(3 * 24 * H)));
    }

    #[test]
    fn clock_set_back_does_not_stop_checks() {
        let mut s = Schedule::default();
        s.record(at(10 * H), true);
        assert!(s.due(at(0)));
    }
}
