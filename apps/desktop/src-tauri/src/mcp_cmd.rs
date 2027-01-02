//! The local MCP server's side of the app: starts it when the person turns it on in Settings,
//! and shows how to connect an AI app. What the server may do is decided in `ceevee-mcp`.

use std::sync::{Arc, Mutex};

use ceevee_db::Db;
use ceevee_mcp::Mcp;
use serde::Serialize;
use specta::Type;

/// The running server, once the person has turned it on.
#[derive(Default)]
pub struct McpState {
    server: Mutex<Option<Arc<Mcp>>>,
    /// Where the connection file for stdio mode lives, once the app knows its data folder.
    file: Mutex<Option<std::path::PathBuf>>,
}

impl McpState {
    fn get(&self) -> Option<Arc<Mcp>> {
        self.server.lock().ok().and_then(|g| g.clone())
    }
    fn file(&self) -> Option<std::path::PathBuf> {
        self.file.lock().ok().and_then(|g| g.clone())
    }
    /// Swap the running server, and keep the stdio connection file in step with it.
    fn replace(&self, next: Option<Arc<Mcp>>, token: &str) {
        if let Ok(mut g) = self.server.lock() {
            if let Some(old) = g.take() {
                old.stop();
            }
            if let Some(file) = self.file() {
                match &next {
                    Some(m) => {
                        let c = ceevee_mcp::stdio::Connection {
                            port: m.port(),
                            token: token.to_owned(),
                        };
                        if let Err(e) = ceevee_mcp::stdio::write_connection(&file, &c) {
                            tracing::warn!("could not write the MCP connection file: {e}");
                        }
                    }
                    None => ceevee_mcp::stdio::remove_connection(&file),
                }
            }
            *g = next;
        }
    }
}

async fn token(db: &Db) -> Result<String, String> {
    if let Some(t) = db
        .get_setting(ceevee_mcp::SETTING_TOKEN)
        .await
        .map_err(|e| e.to_string())?
        .filter(|t| !t.is_empty())
    {
        return Ok(t);
    }
    let t = ceevee_mcp::generate_token();
    db.set_setting(ceevee_mcp::SETTING_TOKEN, &t)
        .await
        .map_err(|e| e.to_string())?;
    Ok(t)
}

async fn enabled(db: &Db) -> bool {
    db.get_setting(ceevee_mcp::SETTING_ENABLED)
        .await
        .ok()
        .flatten()
        .is_none_or(|v| v != "0")
}

async fn start(state: &McpState, db: &Db) -> Result<(), String> {
    let t = token(db).await?;
    let mcp = Mcp::start(db.clone(), t.clone()).await?;
    state.replace(Some(Arc::new(mcp)), &t);
    Ok(())
}

/// Start the server in the background unless the person turned it off. It is on by default, which
/// is safe because it listens only on this computer, needs the secret and refuses browsers.
pub fn setup(app: &tauri::App, db: Db) {
    use tauri::Manager;
    let state = McpState::default();
    if let Ok(dir) = crate::paths::folder(app.handle(), crate::paths::Folder::Data) {
        let file = dir.join("mcp").join("connection.json");
        // A file left by an earlier run points at nothing, so clear it.
        ceevee_mcp::stdio::remove_connection(&file);
        if let Ok(mut f) = state.file.lock() {
            *f = Some(file);
        }
    }
    app.manage(state);
    let handle = app.handle().clone();
    tauri::async_runtime::spawn(async move {
        if !enabled(&db).await {
            return;
        }
        if let Some(state) = handle.try_state::<McpState>() {
            if let Err(e) = start(&state, &db).await {
                tracing::warn!("MCP server not started: {e}");
            }
        }
    });
}

/// What the AI apps tab shows.
#[derive(Debug, Clone, Serialize, Type)]
pub struct McpView {
    /// The person turned the server on.
    pub enabled: bool,
    /// It is listening now.
    pub running: bool,
    /// The address AI apps connect to. Empty when not running.
    pub url: String,
    /// The secret AI apps must send. Empty when the server is off.
    pub token: String,
    /// A command that adds CeeVee to Claude Code. Empty when not running.
    pub claude_code_command: String,
    /// Settings for Claude Desktop's config file (`mcpServers`). Empty when not running.
    pub claude_desktop_config: String,
}

async fn view(state: &McpState, db: &Db) -> Result<McpView, String> {
    let on = enabled(db).await;
    let Some(mcp) = state.get() else {
        return Ok(McpView {
            enabled: on,
            running: false,
            url: String::new(),
            token: String::new(),
            claude_code_command: String::new(),
            claude_desktop_config: String::new(),
        });
    };
    let url = format!("http://127.0.0.1:{}/mcp", mcp.port());
    let t = token(db).await?;
    let desktop = state.file().and_then(|file| {
        let exe = std::env::current_exe().ok()?;
        serde_json::to_string_pretty(&serde_json::json!({
            "mcpServers": { "ceevee": {
                "command": exe.to_string_lossy(),
                "args": ["--mcp-stdio", file.to_string_lossy()],
            } }
        }))
        .ok()
    });
    Ok(McpView {
        enabled: on,
        running: true,
        claude_desktop_config: desktop.unwrap_or_default(),
        claude_code_command: format!(
            "claude mcp add --transport http ceevee {url} --header \"Authorization: Bearer {t}\""
        ),
        url,
        token: t,
    })
}

#[tauri::command]
#[specta::specta]
pub async fn mcp_status(
    state: tauri::State<'_, McpState>,
    db: tauri::State<'_, Db>,
) -> Result<McpView, String> {
    view(&state, &db).await
}

/// Turn the local MCP server on or off.
#[tauri::command]
#[specta::specta]
pub async fn set_mcp_enabled(
    state: tauri::State<'_, McpState>,
    db: tauri::State<'_, Db>,
    enabled: bool,
) -> Result<McpView, String> {
    db.set_setting(ceevee_mcp::SETTING_ENABLED, if enabled { "1" } else { "0" })
        .await
        .map_err(|e| e.to_string())?;
    if enabled {
        start(&state, &db).await?;
    } else {
        state.replace(None, "");
    }
    view(&state, &db).await
}

/// Make a new secret. Every AI app connected with the old one must be set up again.
#[tauri::command]
#[specta::specta]
pub async fn reset_mcp_token(
    state: tauri::State<'_, McpState>,
    db: tauri::State<'_, Db>,
) -> Result<McpView, String> {
    db.set_setting(ceevee_mcp::SETTING_TOKEN, &ceevee_mcp::generate_token())
        .await
        .map_err(|e| e.to_string())?;
    if state.get().is_some() {
        start(&state, &db).await?;
    }
    view(&state, &db).await
}
