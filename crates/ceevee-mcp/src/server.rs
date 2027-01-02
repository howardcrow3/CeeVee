//! A very small HTTP/1.1 server for MCP's "Streamable HTTP" transport (one JSON reply per POST).
//! Like the browser bridge it is hand-written so the app carries no web framework, answers only
//! on the loopback address, and refuses anything that does not carry the secret token.

use std::sync::Arc;
use std::time::Duration;

use ceevee_db::Db;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};

use crate::rpc;

pub const FIRST_PORT: u16 = 47841;
pub const PORT_COUNT: u16 = 10;

const MAX_HEADERS: usize = 16 * 1024;
const MAX_BODY: usize = 1024 * 1024;

/// A fresh secret: 32 random bytes as hex.
pub fn generate_token() -> String {
    let mut buf = [0u8; 32];
    getrandom::fill(&mut buf).expect("the operating system can give random bytes");
    buf.iter().map(|b| format!("{b:02x}")).collect()
}

struct Shared {
    db: Db,
    token: String,
    port: u16,
}

/// The running server. Call [`Mcp::stop`] to turn it off.
pub struct Mcp {
    shared: Arc<Shared>,
    task: tokio::task::JoinHandle<()>,
}

impl Mcp {
    /// Listen on the first free port in the range.
    pub async fn start(db: Db, token: String) -> Result<Self, String> {
        for p in FIRST_PORT..FIRST_PORT + PORT_COUNT {
            if let Ok(l) = TcpListener::bind(("127.0.0.1", p)).await {
                return Self::start_on(l, db, token);
            }
        }
        Err("no free port for the MCP server".into())
    }

    /// Listen on an existing listener (tests use port 0).
    pub fn start_on(listener: TcpListener, db: Db, token: String) -> Result<Self, String> {
        let port = listener.local_addr().map_err(|e| e.to_string())?.port();
        let shared = Arc::new(Shared { db, token, port });
        let s = shared.clone();
        let task = tokio::spawn(async move {
            loop {
                let Ok((stream, _)) = listener.accept().await else {
                    continue;
                };
                let s = s.clone();
                tokio::spawn(async move {
                    let _ = tokio::time::timeout(Duration::from_secs(30), handle(stream, s)).await;
                });
            }
        });
        Ok(Self { shared, task })
    }

    pub fn port(&self) -> u16 {
        self.shared.port
    }

    pub fn stop(&self) {
        self.task.abort();
    }
}

struct Request {
    method: String,
    path: String,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }
}

struct Response {
    status: u16,
    body: String,
}

fn reply(status: u16, v: &Value) -> Response {
    Response {
        status,
        body: v.to_string(),
    }
}

fn fail(status: u16, message: &str) -> Response {
    reply(status, &json!({ "error": message }))
}

async fn read_request(stream: &mut TcpStream) -> Result<Request, Response> {
    let mut buf: Vec<u8> = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break i;
        }
        if buf.len() > MAX_HEADERS {
            return Err(fail(431, "headers too large"));
        }
        let n = stream
            .read(&mut chunk)
            .await
            .map_err(|_| fail(400, "unreadable request"))?;
        if n == 0 {
            return Err(fail(400, "incomplete request"));
        }
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).to_string();
    let mut lines = head.split("\r\n");
    let first = lines.next().unwrap_or("");
    let mut parts = first.split_whitespace();
    let (Some(method), Some(path)) = (parts.next(), parts.next()) else {
        return Err(fail(400, "bad request line"));
    };
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))
        .collect();
    let len: usize = headers
        .iter()
        .find(|(k, _)| k == "content-length")
        .and_then(|(_, v)| v.parse().ok())
        .unwrap_or(0);
    if len > MAX_BODY {
        return Err(fail(413, "body too large"));
    }
    let mut body = buf[head_end + 4..].to_vec();
    while body.len() < len {
        let n = stream
            .read(&mut chunk)
            .await
            .map_err(|_| fail(400, "unreadable body"))?;
        if n == 0 {
            return Err(fail(400, "incomplete body"));
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(len);
    Ok(Request {
        method: method.to_string(),
        path: path.split('?').next().unwrap_or(path).to_string(),
        headers,
        body,
    })
}

/// Same-length comparison that does not stop at the first difference.
fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |d, (x, y)| d | (x ^ y)) == 0
}

fn is_loopback_host(h: &str) -> bool {
    let name = h.rsplit_once(':').map_or(h, |(n, _)| n);
    matches!(name, "127.0.0.1" | "localhost" | "[::1]")
}

async fn route(req: &Request, s: &Shared) -> Response {
    // Guard against a web page in the person's browser reaching in (DNS rebinding, MCP spec):
    // a browser always sends an Origin on cross-site requests, and local AI apps do not.
    if req.header("origin").is_some() {
        return fail(403, "browsers are not allowed here");
    }
    if req.header("host").is_some_and(|h| !is_loopback_host(h)) {
        return fail(403, "wrong host");
    }
    if req.path != "/mcp" {
        return fail(404, "not found");
    }
    let given = req
        .header("authorization")
        .and_then(|v| v.strip_prefix("Bearer "))
        .unwrap_or("");
    if !same(given, &s.token) {
        return fail(401, "missing or wrong token");
    }
    if req.method != "POST" {
        return fail(405, "use POST");
    }
    let Ok(msg) = serde_json::from_slice::<Value>(&req.body) else {
        return reply(
            400,
            &json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32700, "message": "parse error" } }),
        );
    };
    if msg.is_array() {
        return reply(
            400,
            &json!({ "jsonrpc": "2.0", "id": null, "error": { "code": -32600, "message": "batches are not supported" } }),
        );
    }
    match rpc::handle(&s.db, &msg).await {
        Some(v) => reply(200, &v),
        None => Response {
            status: 202,
            body: String::new(),
        },
    }
}

async fn handle(mut stream: TcpStream, shared: Arc<Shared>) {
    let resp = match read_request(&mut stream).await {
        Ok(req) => route(&req, &shared).await,
        Err(r) => r,
    };
    let reason = match resp.status {
        200 => "OK",
        202 => "Accepted",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        413 => "Payload Too Large",
        _ => "Error",
    };
    let out = format!(
        "HTTP/1.1 {} {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{}",
        resp.status,
        reason,
        resp.body.len(),
        resp.body
    );
    let _ = stream.write_all(out.as_bytes()).await;
    let _ = stream.shutdown().await;
}
