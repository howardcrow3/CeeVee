//! Stdio mode, for apps such as Claude Desktop that start a program and talk to it over
//! standard input and output. It is only a go-between: each line it reads is passed to the
//! running app's local server, so the off switch, the secret and the approval queue all stay
//! exactly as they are. If CeeVee is closed, or the setting is off, it says so.

use std::io::{BufRead, Read, Write};
use std::net::TcpStream;
use std::path::Path;
use std::time::Duration;

use serde_json::{json, Value};

/// Where the running app tells the go-between how to reach it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    pub port: u16,
    pub token: String,
}

/// Write the connection file. Other users of this computer must not read it: it holds the
/// secret, so on Unix it is private to the owner (on Windows it sits in the user's own folder).
pub fn write_connection(path: &Path, c: &Connection) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let text = json!({ "port": c.port, "token": c.token }).to_string();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        f.write_all(text.as_bytes())
    }
    #[cfg(not(unix))]
    {
        std::fs::write(path, text)
    }
}

/// Remove the connection file, when the server stops.
pub fn remove_connection(path: &Path) {
    let _ = std::fs::remove_file(path);
}

fn read_connection(path: &Path) -> Option<Connection> {
    let v: Value = serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    Some(Connection {
        port: u16::try_from(v["port"].as_u64()?).ok()?,
        token: v["token"].as_str()?.to_string(),
    })
}

const NOT_RUNNING: &str = "CeeVee is not running, or the Claude & ChatGPT setting is off. Open CeeVee, go to Settings, Claude & ChatGPT, and turn it on.";

/// Post one message. `Ok(None)` is an accepted notification; `Err` is unreachable or refused.
fn forward(c: &Connection, line: &str) -> Result<Option<String>, String> {
    let mut s = TcpStream::connect_timeout(
        &std::net::SocketAddr::from(([127, 0, 0, 1], c.port)),
        Duration::from_secs(3),
    )
    .map_err(|_| NOT_RUNNING.to_string())?;
    s.set_read_timeout(Some(Duration::from_secs(120))).ok();
    let req = format!(
        "POST /mcp HTTP/1.1\r\nHost: 127.0.0.1:{}\r\nAuthorization: Bearer {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
        c.port,
        c.token,
        line.len(),
        line
    );
    s.write_all(req.as_bytes()).map_err(|e| e.to_string())?;
    let mut out = String::new();
    s.read_to_string(&mut out).map_err(|e| e.to_string())?;
    let status: u16 = out
        .split_whitespace()
        .nth(1)
        .and_then(|s| s.parse().ok())
        .ok_or("unreadable reply from CeeVee")?;
    let body = out.split_once("\r\n\r\n").map_or("", |(_, b)| b).trim();
    match status {
        202 => Ok(None),
        401 => Err("CeeVee's secret changed. Restart this AI app so it connects again.".into()),
        _ if body.is_empty() => Err(format!("CeeVee answered with status {status}")),
        _ => Ok(Some(body.to_string())),
    }
}

/// Pass every line from `input` to the app and write each reply as one line to `output`.
/// `connection_file` is read for every message, so the app can be started or stopped meanwhile.
pub fn run<R: BufRead, W: Write>(connection_file: &Path, input: R, mut output: W) {
    for line in input.lines() {
        let Ok(line) = line else { break };
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let result = read_connection(connection_file)
            .ok_or_else(|| NOT_RUNNING.to_string())
            .and_then(|c| forward(&c, line));
        let reply = match result {
            Ok(r) => r,
            Err(message) => {
                // Only a request (it has an id) gets an answer; a notification is dropped.
                let id = serde_json::from_str::<Value>(line)
                    .ok()
                    .and_then(|v| v.get("id").cloned());
                id.map(|id| {
                    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": -32000, "message": message } })
                        .to_string()
                })
            }
        };
        if let Some(r) = reply {
            if writeln!(output, "{r}")
                .and_then(|()| output.flush())
                .is_err()
            {
                break;
            }
        }
    }
}
