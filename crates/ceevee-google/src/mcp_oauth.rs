//! Sign in to a job site's MCP connector (Indeed, and any other board that asks for one).
//!
//! The standard MCP flow: read the server's protected-resource notes, find its authorization
//! server, register CeeVee as a client on the spot if the site allows it (RFC 7591), then run the
//! same PKCE sign-in with a local redirect that the Google sign-in uses. Passwords are typed on the
//! site's own page in the person's browser; CeeVee only ever receives tokens.

use ceevee_core::{Error, Result};
use serde_json::{json, Value};
use tokio::io::AsyncWriteExt;
use tokio::net::TcpListener;

use crate::oauth::{
    http_ok, pkce, random_token, wait_for_code, OAuthClient, Tokens, DONE_PAGE, ERROR_PAGE,
};

fn err(e: impl std::fmt::Display) -> Error {
    Error::Other(format!("Sign-in: {e}"))
}

/// Where a connector's sign-in lives.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Discovery {
    /// The connector address, sent as the `resource` (RFC 8707).
    pub resource: String,
    pub auth_url: String,
    pub token_url: String,
    /// Present when the site lets apps register themselves.
    pub registration_endpoint: Option<String>,
    pub scopes_supported: Vec<String>,
}

/// The well-known address of a connector's protected-resource notes (RFC 9728): the path of the
/// connector goes after the well-known part.
pub fn resource_metadata_url(mcp_url: &str) -> Option<String> {
    let (scheme, rest) = mcp_url.split_once("://")?;
    let (host, path) = rest.split_once('/').map_or((rest, ""), |(h, p)| (h, p));
    let path = path.split(['?', '#']).next().unwrap_or("");
    Some(if path.is_empty() {
        format!("{scheme}://{host}/.well-known/oauth-protected-resource")
    } else {
        format!("{scheme}://{host}/.well-known/oauth-protected-resource/{path}")
    })
}

fn strings(v: Option<&Value>) -> Vec<String> {
    v.and_then(Value::as_array)
        .map(|a| {
            a.iter()
                .filter_map(|x| x.as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default()
}

/// The first authorization server named in the protected-resource notes.
pub fn parse_resource_metadata(json: &str) -> Option<String> {
    let v: Value = serde_json::from_str(json).ok()?;
    strings(v.get("authorization_servers")).into_iter().next()
}

/// The sign-in addresses in an authorization server's metadata (RFC 8414).
pub fn parse_server_metadata(mcp_url: &str, json: &str) -> Option<Discovery> {
    let v: Value = serde_json::from_str(json).ok()?;
    let pkce_ok = strings(v.get("code_challenge_methods_supported"))
        .iter()
        .any(|m| m == "S256");
    if !pkce_ok {
        return None;
    }
    Some(Discovery {
        resource: mcp_url.to_string(),
        auth_url: v.get("authorization_endpoint")?.as_str()?.to_string(),
        token_url: v.get("token_endpoint")?.as_str()?.to_string(),
        registration_endpoint: v
            .get("registration_endpoint")
            .and_then(Value::as_str)
            .map(str::to_string),
        scopes_supported: strings(v.get("scopes_supported")),
    })
}

async fn get_text(url: &str) -> Result<String> {
    let r = reqwest::Client::new()
        .get(url)
        .header("accept", "application/json")
        .timeout(std::time::Duration::from_secs(20))
        .send()
        .await
        .map_err(err)?;
    if !r.status().is_success() {
        return Err(err(format!("{url} answered {}", r.status())));
    }
    r.text().await.map_err(err)
}

/// Find how to sign in to a connector.
pub async fn discover(mcp_url: &str) -> Result<Discovery> {
    let notes = resource_metadata_url(mcp_url).ok_or_else(|| err("not a web address"))?;
    let server = parse_resource_metadata(&get_text(&notes).await?)
        .ok_or_else(|| err("the site does not say where to sign in"))?;
    let server = server.trim_end_matches('/');
    let mut last = err("the site has no sign-in information");
    for path in [
        "/.well-known/oauth-authorization-server",
        "/.well-known/openid-configuration",
    ] {
        match get_text(&format!("{server}{path}")).await {
            Ok(t) => match parse_server_metadata(mcp_url, &t) {
                Some(d) => return Ok(d),
                None => last = err("the site's sign-in is not one CeeVee can use"),
            },
            Err(e) => last = e,
        }
    }
    Err(last)
}

/// Register CeeVee with the site for this redirect address and return the client id.
pub async fn register(endpoint: &str, redirect: &str, scope: &str) -> Result<String> {
    let mut body = json!({
        "client_name": "CeeVee",
        "redirect_uris": [redirect],
        "grant_types": ["authorization_code", "refresh_token"],
        "response_types": ["code"],
        "token_endpoint_auth_method": "none",
    });
    if !scope.is_empty() {
        body["scope"] = json!(scope);
    }
    let r = reqwest::Client::new()
        .post(endpoint)
        .timeout(std::time::Duration::from_secs(20))
        .header("content-type", "application/json")
        .body(body.to_string())
        .send()
        .await
        .map_err(err)?;
    let ok = r.status().is_success();
    let v: Value = serde_json::from_str(&r.text().await.map_err(err)?).map_err(err)?;
    if !ok {
        let why = v["error_description"]
            .as_str()
            .unwrap_or("registration refused");
        return Err(err(why));
    }
    v["client_id"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| err("the site gave no client id"))
}

/// A finished sign-in. Keep `client_id` and `token_url` with the refresh token: they are needed to
/// refresh it later.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Connection {
    pub client_id: String,
    pub token_url: String,
    pub tokens: Tokens,
}

fn client(d: &Discovery, client_id: &str) -> OAuthClient {
    OAuthClient {
        client_id: client_id.into(),
        client_secret: None,
        auth_url: d.auth_url.clone(),
        token_url: d.token_url.clone(),
        revoke_url: String::new(),
        resource: Some(d.resource.clone()),
    }
}

/// Sign in. `preset_client` is a client id the site gave CeeVee ahead of time; without one the
/// site must allow registration. `brand` names the site on the "connected" page. Gives up when
/// `cancel` is notified or `wait` runs out; the local port is released either way.
pub async fn sign_in(
    d: &Discovery,
    preset_client: Option<&str>,
    scopes: &[&str],
    brand: &str,
    open_browser: impl FnOnce(&str),
    cancel: &tokio::sync::Notify,
    wait: std::time::Duration,
) -> Result<Connection> {
    let listener = TcpListener::bind("127.0.0.1:0").await.map_err(err)?;
    let port = listener.local_addr().map_err(err)?.port();
    let redirect = format!("http://127.0.0.1:{port}/");
    let client_id = match (preset_client, &d.registration_endpoint) {
        (Some(id), _) => id.to_string(),
        (None, Some(ep)) => register(ep, &redirect, &scopes.join(" ")).await?,
        (None, None) => {
            return Err(err(format!(
                "{brand} does not let apps sign in on their own yet"
            )))
        }
    };
    let c = client(d, &client_id);
    let p = pkce()?;
    let state = random_token(16)?;
    open_browser(&c.authorization_url(&redirect, &p.challenge, &state, scopes));
    let (code, mut sock) = tokio::select! {
        r = tokio::time::timeout(wait, wait_for_code(&listener, &state)) => r
            .map_err(|_| err("timed out waiting for you to finish signing in"))?
            .map_err(|e| Error::Other(e.to_string().replace("Google sign-in: ", "Sign-in: ")))?,
        () = cancel.notified() => return Err(err("sign-in cancelled")),
    };
    drop(listener);
    let outcome = c.exchange(&code, &p.verifier, &redirect).await;
    if let Some(sock) = sock.as_mut() {
        let page = if outcome.is_ok() {
            DONE_PAGE
        } else {
            ERROR_PAGE
        };
        let page = page.replace("Google", brand);
        let _ = sock.write_all(http_ok(&page).as_bytes()).await;
        let _ = sock.shutdown().await;
    }
    Ok(Connection {
        client_id,
        token_url: d.token_url.clone(),
        tokens: outcome?,
    })
}

/// A fresh access token. Returns the new refresh token too when the site rotates it, and how many
/// seconds the access token lasts.
pub async fn refresh(
    d: &Discovery,
    client_id: &str,
    refresh_token: &str,
) -> Result<(String, Option<String>, u64)> {
    client(d, client_id).refresh_full(refresh_token).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_notes_address_puts_the_connector_path_last() {
        assert_eq!(
            resource_metadata_url("https://mcp.indeed.com/claude/mcp").unwrap(),
            "https://mcp.indeed.com/.well-known/oauth-protected-resource/claude/mcp"
        );
        assert_eq!(
            resource_metadata_url("https://api.ziprecruiter.com").unwrap(),
            "https://api.ziprecruiter.com/.well-known/oauth-protected-resource"
        );
        assert!(resource_metadata_url("nonsense").is_none());
    }

    #[test]
    fn reads_the_authorization_server_and_its_sign_in_addresses() {
        let notes = r#"{"resource":"x","authorization_servers":["https://secure.indeed.com"]}"#;
        assert_eq!(
            parse_resource_metadata(notes).as_deref(),
            Some("https://secure.indeed.com")
        );
        let meta = r#"{"authorization_endpoint":"https://a/authorize","token_endpoint":"https://a/token",
            "registration_endpoint":"https://a/register","code_challenge_methods_supported":["S256"],
            "scopes_supported":["x"]}"#;
        let d = parse_server_metadata("https://m/mcp", meta).unwrap();
        assert_eq!(
            d.registration_endpoint.as_deref(),
            Some("https://a/register")
        );
        assert_eq!(d.resource, "https://m/mcp");
        // A server without PKCE is not one CeeVee can use.
        let no_pkce = meta.replace("S256", "plain");
        assert!(parse_server_metadata("https://m/mcp", &no_pkce).is_none());
    }

    #[test]
    fn the_sign_in_address_names_the_connector() {
        let d = Discovery {
            resource: "https://m/mcp".into(),
            auth_url: "https://a/authorize".into(),
            token_url: "https://a/token".into(),
            registration_endpoint: None,
            scopes_supported: vec![],
        };
        let url =
            client(&d, "cid").authorization_url("http://127.0.0.1:1/", "ch", "st", &["a", "b"]);
        assert!(url.contains("resource=https%3A%2F%2Fm%2Fmcp"), "{url}");
        assert!(url.contains("scope=a%20b"));
        assert!(!url.contains("access_type"));
    }
}
