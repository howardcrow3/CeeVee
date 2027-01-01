//! The real browser: Chrome or Edge driven over the DevTools protocol, behind [`BrowserDriver`].
//!
//! Fields are found by a small script that labels every visible form control with a
//! `data-ceevee-id` and reports its label, type and options. Filling sets the value the way a
//! person typing would (so the page's own scripts see `input` and `change` events). File uploads
//! go through the DevTools file-input call, which does not need an open file dialog.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Weak};
use std::time::Duration;

use ceevee_core::{Error, Result};
use chromiumoxide::browser::{Browser, BrowserConfig};
use chromiumoxide::cdp::browser_protocol::dom::SetFileInputFilesParams;
use chromiumoxide::cdp::browser_protocol::target::CreateTargetParams;
use chromiumoxide::Page;
use futures::StreamExt;
use serde_json::Value;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

use crate::ats::{detect, Ats};
use crate::engine::{BrowserDriver, FormField, Input};

fn err(e: impl std::fmt::Display) -> Error {
    Error::Other(format!("browser: {e}"))
}

/// The files Chrome leaves in a profile folder to say "this profile is in use".
const SINGLETON_FILES: [&str; 3] = ["SingletonLock", "SingletonSocket", "SingletonCookie"];

/// What a person is told when the browser cannot start. The raw reason goes to the log only.
pub const BROWSER_BUSY: &str =
    "CeeVee's browser window is already open somewhere else. Close it, then try again.";
pub const BROWSER_FAILED: &str =
    "CeeVee could not open its browser. Close any Chrome or Edge window CeeVee opened, then try again.";

/// The process id in a Chrome `SingletonLock`, which is a link whose target reads `host-pid`.
pub fn lock_owner_pid(profile_dir: &Path) -> Option<u32> {
    let target = std::fs::read_link(profile_dir.join("SingletonLock")).ok()?;
    target
        .to_string_lossy()
        .rsplit('-')
        .next()?
        .trim()
        .parse()
        .ok()
}

fn process_alive(pid: u32) -> bool {
    if cfg!(unix) {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .output()
            .map(|o| o.status.success())
            .unwrap_or(false)
    } else {
        // Chrome on Windows does not leave these files, so there is no owner to look for.
        false
    }
}

/// True when a browser that CeeVee (or anyone) started is still running on this profile.
pub fn profile_in_use(profile_dir: &Path) -> bool {
    lock_owner_pid(profile_dir).is_some_and(process_alive)
}

/// Remove the lock files a crashed browser left behind. Returns how many were removed.
/// Never call this while [`profile_in_use`] is true.
pub fn clear_stale_locks(profile_dir: &Path) -> usize {
    SINGLETON_FILES
        .iter()
        .filter(|f| {
            let p = profile_dir.join(f);
            // The lock is a dangling link, so `exists()` would say no; check the link itself.
            p.symlink_metadata().is_ok() && std::fs::remove_file(&p).is_ok()
        })
        .count()
}

/// The debugging address a running browser wrote into its profile, when it has one.
fn running_endpoint(profile_dir: &Path) -> Option<String> {
    let text = std::fs::read_to_string(profile_dir.join("DevToolsActivePort")).ok()?;
    let port: u16 = text.lines().next()?.trim().parse().ok()?;
    (port != 0).then(|| format!("http://127.0.0.1:{port}"))
}

fn is_singleton_error(e: &str) -> bool {
    e.contains("ProcessSingleton") || e.contains("SingletonLock")
}

/// Where Chrome or Edge usually lives on the two supported systems.
pub fn find_browser() -> Option<PathBuf> {
    if cfg!(feature = "appstore") {
        return None;
    }
    let candidates: &[&str] = &[
        r"C:\Program Files\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Google\Chrome\Application\chrome.exe",
        r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe",
        r"C:\Program Files\Microsoft\Edge\Application\msedge.exe",
        "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome",
        "/Applications/Microsoft Edge.app/Contents/MacOS/Microsoft Edge",
    ];
    candidates.iter().map(PathBuf::from).find(|p| p.exists())
}

/// How long to wait for a form to appear: up to 8 seconds.
const FORM_TRIES: u32 = 16;
/// How often a page with fields but none on show is read again.
const READ_TRIES: u32 = 6;
const FORM_PAUSE: std::time::Duration = std::time::Duration::from_millis(500);

const COUNT_FIELDS: &str =
    "document.querySelectorAll('input:not([type=hidden]), textarea, select, [role=radio]').length";

/// How the extension finds and answers questions with a set of choices. The app's browser runs the
/// same two files, so a form is read the same way in both.
const LIB_JS: &str = include_str!("../../../extension/lib.js");
const CHOICES_JS: &str = include_str!("../../../extension/choices.js");

/// `body` as a script that can use the extension's helpers as `L`, without leaving them in the page.
fn with_helpers(body: &str) -> String {
    format!(
        "(() => {{ const root = {{}};
        ((globalThis, module) => {{ {LIB_JS}\n{CHOICES_JS}\n }})(root);
        const L = root.CeeVeeLib; const C = L.choices;
        return ({body}); }})()"
    )
}

/// Labels the form controls and describes them. Returns a JSON string.
const LIST_FIELDS: &str = r#"(async () => {
  const out = [];
  const seen = new Set();
  let n = 0;
  const text = (el) => (el && el.textContent ? el.textContent.replace(/\s+/g, ' ').trim() : '');
  const labelOf = (el) => {
    // An upload button often says only "Attach"; what to attach is on the group around it.
    const group = el.type === 'file' && el.closest('[role="group"]');
    if (group) {
      const named = text(document.getElementById(group.getAttribute('aria-labelledby'))) || group.getAttribute('aria-label');
      if (named) return named;
    }
    if (el.getAttribute('aria-label')) return el.getAttribute('aria-label').trim();
    if (el.id) {
      const l = document.querySelector('label[for="' + CSS.escape(el.id) + '"]');
      if (l) return text(l);
    }
    const wrap = el.closest('label');
    if (wrap) return text(wrap);
    const by = el.getAttribute('aria-labelledby');
    if (by) return by.split(/\s+/).map((i) => text(document.getElementById(i))).join(' ').trim();
    return (el.getAttribute('placeholder') || el.getAttribute('name') || '').trim();
  };
  for (const el of document.querySelectorAll('input, textarea, select, ' + C.CHOICES)) {
    if (el.matches(C.CHOICES)) {
      if (seen.has(el)) continue;
      const set = C.choiceSet(el).filter((x) => !x.disabled && C.choiceVisible(x));
      set.forEach((x) => seen.add(x));
      if (set.length < 2) continue;
      const id = 'c' + (++n);
      set.forEach((x) => x.setAttribute('data-ceevee-id', id));
      const q = C.questionFor(set);
      out.push({
        id, label: L.cleanLabel(q.text), input: 'select', options: set.map(C.choiceText),
        required: q.required || set.some((x) => x.required) || !!set[0].closest('[aria-required="true"]'),
      });
      continue;
    }
    const t = (el.getAttribute('type') || '').toLowerCase();
    if (['hidden', 'submit', 'button', 'image', 'reset'].includes(t)) continue;
    if (t === 'checkbox' && C.isYesNoGroup(el.closest('[role="group"]'))) continue; // the hidden half of the buttons
    let above = null;
    if (t === 'checkbox') {
      if (seen.has(el)) continue;
      const set = C.boxSet(el).filter((x) => !x.disabled && C.choiceVisible(x));
      const q = set.length > 1 ? C.questionFor(set) : null;
      if (q && q.text.trim()) {
        const id = 'c' + (++n);
        set.forEach((x) => { seen.add(x); x.setAttribute('data-ceevee-id', id); });
        out.push({
          id, label: L.cleanLabel(q.text), input: 'several', options: set.map(C.choiceText),
          required: q.required || set.some((x) => x.required) || !!set[0].closest('[aria-required="true"]'),
        });
        continue;
      }
      if (set.length === 1) above = C.statementFor(el);
    }
    const r = el.getBoundingClientRect();
    const hidden = (r.width === 0 && r.height === 0) && t !== 'file';
    // A script's own helper field is marked aria-hidden; the person never sees it.
    if (hidden || el.disabled || el.getAttribute('aria-hidden') === 'true') continue;
    const id = 'c' + (++n);
    el.setAttribute('data-ceevee-id', id);
    let input = 'text';
    let options = [];
    if (el.tagName === 'TEXTAREA') input = 'textarea';
    else if (el.tagName === 'SELECT') { input = 'select'; options = Array.from(el.options).map((o) => o.textContent.trim()); }
    else if (t === 'checkbox') input = 'checkbox';
    else if (t === 'file') input = 'file';
    else if (C.isCombobox(el)) { options = await C.comboboxOptions(el); input = options.length ? 'select' : C.searches(el) ? 'search' : input; }
    out.push({ id, label: above ? above.text : L.cleanLabel(labelOf(el)), input, options, required: el.required || !!(above && above.required) || el.getAttribute('aria-required') === 'true' });
  }
  return JSON.stringify(out);
})()"#;

/// A running browser. Every form CeeVee has open on one profile is a page of the same browser, and it
/// closes when the last of them does.
struct Running {
    browser: Browser,
    /// True when this joined a browser CeeVee did not start, so closing must leave it open.
    attached: bool,
    pump: JoinHandle<()>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.pump.abort();
    }
}

/// The browsers this app has open, by profile folder. Also held while one starts, so that two forms
/// opened at once share it. Chrome refuses a second browser on a profile, and on Windows it leaves
/// nothing in the folder that says one is running.
static OPEN: LazyLock<Mutex<HashMap<PathBuf, Weak<Running>>>> = LazyLock::new(Mutex::default);

/// How long a browser may take to start. A busy or slow computer can need more than the 20 seconds
/// the library allows, above all the first time.
const START_WAIT: Duration = Duration::from_secs(60);
/// How long a browser that should be running may take to open a page.
const PAGE_WAIT: Duration = Duration::from_secs(10);

/// One page in a running browser.
pub struct ChromeDriver {
    running: Arc<Running>,
    page: Page,
}

impl ChromeDriver {
    /// Open a page, starting the browser if it is not running. `profile_dir` keeps the person's
    /// logins to job sites between runs.
    pub async fn launch(executable: &Path, profile_dir: &Path, headless: bool) -> Result<Self> {
        let mut open = OPEN.lock().await;
        if let Some(running) = open.get(profile_dir).and_then(Weak::upgrade) {
            // It does not answer when the person closed the window; then a new one is started.
            match Self::on(running).await {
                Ok(d) => return Ok(d),
                Err(e) => tracing::info!("the browser is no longer open: {e}"),
            }
        }
        let d = Self::start_or_join(executable, profile_dir, headless).await?;
        open.insert(profile_dir.to_path_buf(), Arc::downgrade(&d.running));
        Ok(d)
    }

    /// A new page in a running browser.
    async fn on(running: Arc<Running>) -> Result<Self> {
        let page = tokio::time::timeout(PAGE_WAIT, async {
            match running.browser.new_page("about:blank").await {
                Ok(p) => Ok(p),
                // On a Mac the browser keeps running after its last window is closed.
                Err(_) => {
                    let window = CreateTargetParams::builder()
                        .url("about:blank")
                        .new_window(true)
                        .build()
                        .map_err(err)?;
                    running.browser.new_page(window).await.map_err(err)
                }
            }
        })
        .await
        .map_err(err)??;
        Ok(Self { running, page })
    }

    async fn start_or_join(executable: &Path, profile_dir: &Path, headless: bool) -> Result<Self> {
        // A live browser on this profile is reused; a dead one's leftover locks are cleared.
        if profile_in_use(profile_dir) {
            if let Some(url) = running_endpoint(profile_dir) {
                match Self::attach(&url).await {
                    Ok(d) => return Ok(d),
                    Err(e) => tracing::warn!("could not join the running browser: {e}"),
                }
            }
            return Err(Error::Other(BROWSER_BUSY.into()));
        }
        let cleared = clear_stale_locks(profile_dir);
        if cleared > 0 {
            tracing::info!("cleared {cleared} stale browser lock files");
        }
        match Self::start(executable, profile_dir, headless).await {
            Ok(d) => Ok(d),
            Err(e) => {
                tracing::warn!("browser did not start: {e}");
                // One retry after clearing locks, for a lock that appeared between the checks.
                if is_singleton_error(&e.to_string()) && !profile_in_use(profile_dir) {
                    clear_stale_locks(profile_dir);
                    if let Ok(d) = Self::start(executable, profile_dir, headless).await {
                        return Ok(d);
                    }
                }
                let busy = is_singleton_error(&e.to_string());
                Err(Error::Other(
                    if busy { BROWSER_BUSY } else { BROWSER_FAILED }.into(),
                ))
            }
        }
    }

    async fn attach(url: &str) -> Result<Self> {
        let (browser, mut handler) = Browser::connect(url).await.map_err(err)?;
        let pump = tokio::spawn(async move {
            while let Some(event) = handler.next().await {
                if event.is_err() {
                    break;
                }
            }
        });
        Self::on(Arc::new(Running {
            browser,
            attached: true,
            pump,
        }))
        .await
    }

    async fn start(executable: &Path, profile_dir: &Path, headless: bool) -> Result<Self> {
        let mut cfg = BrowserConfig::builder()
            .chrome_executable(executable)
            .launch_timeout(START_WAIT)
            .user_data_dir(profile_dir);
        if !headless {
            cfg = cfg.with_head();
        }
        // Linux CI containers run as root, where Chrome refuses to start without this.
        if cfg!(target_os = "linux") {
            cfg = cfg.no_sandbox();
        }
        let cfg = cfg.build().map_err(err)?;
        let (browser, mut handler) = Browser::launch(cfg).await.map_err(err)?;
        let pump = tokio::spawn(async move {
            while let Some(event) = handler.next().await {
                if event.is_err() {
                    break;
                }
            }
        });
        Self::on(Arc::new(Running {
            browser,
            attached: false,
            pump,
        }))
        .await
    }

    /// Screenshot of the page as PNG bytes, for the confirmation record.
    pub async fn screenshot(&self) -> Result<Vec<u8>> {
        self.page
            .screenshot(chromiumoxide::page::ScreenshotParams::builder().build())
            .await
            .map_err(err)
    }

    /// Close this page, and the browser with it when it is the last page CeeVee has open there.
    pub async fn close(self) -> Result<()> {
        let Self { running, page } = self;
        // Held so that no other form opens in a browser that is closing.
        let _open = OPEN.lock().await;
        match Arc::try_unwrap(running) {
            Ok(mut last) if !last.attached => {
                last.browser.close().await.map_err(err)?;
                // Chrome lets go of the profile once it has ended.
                let _ = tokio::time::timeout(PAGE_WAIT, last.browser.wait()).await;
            }
            Ok(_) | Err(_) => {
                let _ = page.close().await;
            }
        }
        Ok(())
    }

    /// Run a script and return its string result. For tests and diagnostics.
    pub async fn evaluate_for_test(&self, script: &str) -> Result<String> {
        let v = self.eval(script.to_string()).await?;
        Ok(v.as_str().unwrap_or("").to_string())
    }

    async fn eval(&self, script: String) -> Result<Value> {
        let r = self.page.evaluate(script).await.map_err(err)?;
        Ok(r.value().cloned().unwrap_or(Value::Null))
    }
}

/// Clicks the first visible, enabled final submit button. "Apply now" is not one: on a posting it
/// opens the form instead of sending anything.
const CLICK_SUBMIT: &str = r#"(() => {
  const finals = ['submit application', 'submit your application', 'submit', 'send application', 'finish application'];
  const visible = (el) => {
    const r = el.getBoundingClientRect();
    return r.width > 0 && r.height > 0 && getComputedStyle(el).visibility !== 'hidden';
  };
  const els = Array.from(document.querySelectorAll('button, input[type=submit], [role=button]'));
  const hit = els.find((el) => {
    if (el.disabled || !visible(el)) return false;
    const t = (el.value || el.innerText || el.textContent || '').trim().toLowerCase();
    return finals.some((p) => t === p || t.startsWith(p + ' '));
  });
  if (!hit) return 'none';
  hit.click();
  return 'clicked';
})()"#;

/// The addresses of the frames on the page, as a JSON list.
const FRAMES: &str =
    "JSON.stringify(Array.from(document.querySelectorAll('iframe[src]')).map((f) => f.src))";

fn js_str(s: &str) -> String {
    serde_json::to_string(s).unwrap_or_else(|_| "\"\"".into())
}

impl BrowserDriver for ChromeDriver {
    async fn goto(&mut self, url: &str) -> Result<()> {
        self.page.goto(url).await.map_err(err)?;
        self.page.wait_for_navigation().await.map_err(err)?;
        Ok(())
    }

    async fn current_url(&mut self) -> Result<String> {
        Ok(self
            .page
            .url()
            .await
            .map_err(err)?
            .unwrap_or_else(|| "about:blank".into()))
    }

    async fn page_text(&mut self) -> Result<String> {
        let v = self
            .eval("document.body ? document.body.innerText : ''".into())
            .await?;
        Ok(v.as_str().unwrap_or("").to_string())
    }

    async fn fields(&mut self) -> Result<Vec<FormField>> {
        // Many sites build the form by script after the page loads, so read until it is there and has
        // stopped growing. A page with no form at all is given up on after the last try.
        // Counting is cheap; reading opens every dropdown, so that is done once, at the end.
        let mut count = self.eval(COUNT_FIELDS.into()).await?;
        for _ in 0..FORM_TRIES {
            tokio::time::sleep(FORM_PAUSE).await;
            let next = self.eval(COUNT_FIELDS.into()).await?;
            let settled = next.as_u64() > Some(0) && next == count;
            count = next;
            if settled {
                break;
            }
        }
        let mut list: Vec<Value> = Vec::new();
        for _ in 0..READ_TRIES {
            let v = self.eval(with_helpers(LIST_FIELDS)).await?;
            list = serde_json::from_str(v.as_str().unwrap_or("[]")).map_err(err)?;
            // The fields can be there before the page shows them.
            if !list.is_empty() || count.as_u64() == Some(0) {
                break;
            }
            tokio::time::sleep(FORM_PAUSE).await;
        }
        Ok(list
            .into_iter()
            .map(|f| {
                let options = || -> Vec<String> {
                    let list = f["options"].as_array().into_iter().flatten();
                    list.filter_map(|o| o.as_str().map(str::to_string))
                        .collect()
                };
                let input = match f["input"].as_str().unwrap_or("text") {
                    "textarea" => Input::Textarea,
                    "checkbox" => Input::Checkbox,
                    "file" => Input::File,
                    "search" => Input::Search,
                    "select" => Input::Select(options()),
                    "several" => Input::Several(options()),
                    _ => Input::Text,
                };
                FormField {
                    id: f["id"].as_str().unwrap_or("").to_string(),
                    label: f["label"].as_str().unwrap_or("").to_string(),
                    input,
                    required: f["required"].as_bool().unwrap_or(false),
                }
            })
            .collect())
    }

    async fn fill(&mut self, field_id: &str, value: &str) -> Result<bool> {
        let script = format!(
            r#"(() => {{
              const [el, ...more] = document.querySelectorAll('[data-ceevee-id=' + {id} + ']');
              if (!el) return 'missing';
              const v = {value};
              if (more.length && el.type === 'checkbox') return C.tick([el, ...more], v.split('\n')).then((ok) => (ok ? 'ok' : 'refused'));
              if (more.length) return C.choose([el, ...more], v).then((ok) => (ok ? 'ok' : 'refused'));
              if (C.isCombobox(el)) return C.pickFromCombobox(el, v).then((ok) => (ok === null ? type() : ok ? 'ok' : 'refused'));
              return type();
              function type() {{
              if (el.tagName === 'SELECT') {{
                const o = Array.from(el.options).find((o) => o.textContent.trim() === v);
                if (!o) return 'no such choice';
                el.value = o.value;
              }} else if (el.type === 'checkbox') {{
                if (el.checked !== (v === 'yes')) el.click();
                return el.checked === (v === 'yes') ? 'ok' : 'refused';
              }} else {{
                const proto = el.tagName === 'TEXTAREA' ? HTMLTextAreaElement.prototype : HTMLInputElement.prototype;
                Object.getOwnPropertyDescriptor(proto, 'value').set.call(el, v);
              }}
              el.dispatchEvent(new Event('input', {{ bubbles: true }}));
              el.dispatchEvent(new Event('change', {{ bubbles: true }}));
              return 'ok';
              }}
            }})()"#,
            id = js_str(&format!("\"{field_id}\"")),
            value = js_str(value),
        );
        let r = self.eval(with_helpers(&script)).await?;
        match r.as_str() {
            Some("ok") => Ok(true),
            Some("refused") => Ok(false),
            other => Err(err(format!(
                "could not fill {field_id}: {}",
                other.unwrap_or("no answer")
            ))),
        }
    }

    async fn embedded_form(&mut self) -> Result<Option<String>> {
        // The site's own script adds the frame, often a few seconds after the page.
        for _ in 0..FORM_TRIES {
            let v = self.eval(FRAMES.into()).await?;
            let list: Vec<String> =
                serde_json::from_str(v.as_str().unwrap_or("[]")).map_err(err)?;
            if let Some(u) = list.into_iter().find(|u| detect(u) != Ats::Unknown) {
                return Ok(Some(u));
            }
            tokio::time::sleep(FORM_PAUSE).await;
        }
        Ok(None)
    }

    async fn click_submit(&mut self) -> Result<bool> {
        let r = self.eval(CLICK_SUBMIT.into()).await?;
        if r.as_str() != Some("clicked") {
            return Ok(false);
        }
        // Give the site a moment to answer before the page is read again.
        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
        Ok(true)
    }

    async fn upload(&mut self, field_id: &str, path: &str) -> Result<()> {
        let el = self
            .page
            .find_element(format!("[data-ceevee-id=\"{field_id}\"]"))
            .await
            .map_err(err)?;
        let params = SetFileInputFilesParams::builder()
            .files(vec![path.to_string()])
            .backend_node_id(el.backend_node_id)
            .build()
            .map_err(err)?;
        self.page.execute(params).await.map_err(err)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ceevee-lock-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[cfg(unix)]
    #[test]
    fn stale_lock_is_cleared_and_live_lock_is_kept_in_use() {
        use std::os::unix::fs::symlink;
        let d = temp("stale");
        // A pid that cannot be running.
        symlink("host-4000000000", d.join("SingletonLock")).unwrap();
        symlink("/nowhere", d.join("SingletonSocket")).unwrap();
        std::fs::write(d.join("keep.txt"), "x").unwrap();
        assert_eq!(lock_owner_pid(&d), Some(4_000_000_000));
        assert!(!profile_in_use(&d));
        assert_eq!(clear_stale_locks(&d), 2);
        assert!(d.join("keep.txt").exists());
        assert!(d.join("SingletonLock").symlink_metadata().is_err());

        let live = temp("live");
        symlink(
            format!("host-{}", std::process::id()),
            live.join("SingletonLock"),
        )
        .unwrap();
        assert!(profile_in_use(&live));
    }

    #[test]
    fn running_browser_address_is_read_from_the_profile() {
        let d = temp("port");
        assert_eq!(running_endpoint(&d), None);
        std::fs::write(d.join("DevToolsActivePort"), "9222\n/devtools/browser/abc").unwrap();
        assert_eq!(
            running_endpoint(&d).as_deref(),
            Some("http://127.0.0.1:9222")
        );
    }

    #[test]
    fn the_singleton_error_is_recognised_and_the_message_is_plain() {
        assert!(is_singleton_error(
            "browser: ProcessSingleton ... SingletonLock: File exists"
        ));
        assert!(!BROWSER_BUSY.contains("Singleton"));
        assert!(!BROWSER_FAILED.contains("browser:"));
    }
}
