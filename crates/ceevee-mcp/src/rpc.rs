//! JSON-RPC 2.0 handling for the few MCP methods a tools-only server needs.

use ceevee_db::Db;
use serde_json::{json, Value};

use crate::tools;

const PROTOCOL: &str = "2025-06-18";
/// Older versions we also answer with, so clients that ask for them connect.
const KNOWN: &[&str] = &["2025-06-18", "2025-03-26", "2024-11-05"];

fn err(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn ok(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

/// Answer one message. `None` means it was a notification and needs no reply.
pub async fn handle(db: &Db, msg: &Value) -> Option<Value> {
    let Some(method) = msg.get("method").and_then(Value::as_str) else {
        // A response to something we never sent, or junk.
        return msg
            .get("id")
            .map(|id| err(id.clone(), -32600, "not a request"));
    };
    let Some(id) = msg.get("id").cloned() else {
        return None; // notification, e.g. notifications/initialized
    };
    let params = msg.get("params").cloned().unwrap_or(Value::Null);
    Some(match method {
        "initialize" => {
            let asked = params["protocolVersion"].as_str().unwrap_or(PROTOCOL);
            let version = if KNOWN.contains(&asked) {
                asked
            } else {
                PROTOCOL
            };
            ok(
                id,
                json!({
                    "protocolVersion": version,
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": "ceevee", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": "CeeVee is the user's job-search app. Read tools return their \
                        jobs, applications, companies and profile. Anything that changes data is only \
                        a proposal the user must approve inside CeeVee."
                }),
            )
        }
        "ping" => ok(id, json!({})),
        "tools/list" => ok(id, json!({ "tools": tools::list() })),
        "tools/call" => {
            let Some(name) = params["name"].as_str() else {
                return Some(err(id, -32602, "missing tool name"));
            };
            let args = params
                .get("arguments")
                .cloned()
                .unwrap_or_else(|| json!({}));
            if !tools::exists(name) {
                return Some(err(id, -32602, &format!("unknown tool {name}")));
            }
            // A failing tool is a normal result the model can read, not a protocol error.
            let (text, is_error) = match tools::call(db, name, &args).await {
                Ok(v) => (serde_json::to_string_pretty(&v).unwrap_or_default(), false),
                Err(e) => (e, true),
            };
            ok(
                id,
                json!({ "content": [{ "type": "text", "text": text }], "isError": is_error }),
            )
        }
        _ => err(id, -32601, "method not found"),
    })
}
