//! central-infra's broker (RFC 0001, "Sync", **Signing in to manufakt.io.**): its endpoints from
//! the issuer's discovery document, the authorization code flow with PKCE (S256) through the
//! system browser and a loopback redirect to `http://127.0.0.1:<any free port>/callback`
//! (RFC 8252), the refresh of an access token, and the revocation of a refresh token. A session
//! signs in with the device authorization grant instead (RFC 8628; [`super::device_code`]).

use std::fmt;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::thread;
use std::time::{Duration, Instant};

use serde::Deserialize;

use super::pkce::Pkce;
use super::{Host, Stage};

/// The scopes `nxs` asks for: `offline_access` brings the refresh token, `app:api` the backend.
pub const SCOPES: &str = "openid email groups offline_access app:api";

/// How long `nxs sign-in` waits for the browser to come back to the loopback redirect.
const WAIT: Duration = Duration::from_secs(300);

/// Why the broker gave no tokens.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BrokerError {
    /// The broker could not be reached, or did not answer as an OpenID provider does.
    Unreachable(String),
    /// The broker or the person refused: a denied consent, or a refresh token it no longer takes.
    Refused(String),
    /// The browser could not be opened, or did not come back in time.
    Browser(String),
}

impl fmt::Display for BrokerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BrokerError::Unreachable(e) => write!(f, "the sign-in broker cannot be reached: {e}"),
            BrokerError::Refused(e) => write!(f, "the sign-in was refused: {e}"),
            BrokerError::Browser(e) => {
                write!(f, "the sign-in through the browser did not finish: {e}")
            }
        }
    }
}

/// The broker's endpoints, from its discovery document.
#[derive(Debug, Clone, Deserialize)]
pub struct Endpoints {
    pub authorization_endpoint: String,
    pub token_endpoint: String,
    #[serde(default)]
    pub revocation_endpoint: Option<String>,
    /// Where a session asks for a device code (RFC 8628); `None` at a broker that offers none.
    #[serde(default)]
    pub device_authorization_endpoint: Option<String>,
}

/// The tokens the token endpoint gave.
#[derive(Debug, Clone, Deserialize)]
pub struct Tokens {
    pub access_token: String,
    #[serde(default)]
    pub refresh_token: Option<String>,
    /// How long the access token lasts, in seconds.
    #[serde(default)]
    pub expires_in: Option<u64>,
}

/// The endpoints of `stage`'s broker.
pub fn discover(stage: &Stage) -> Result<Endpoints, BrokerError> {
    let url = format!(
        "{}/.well-known/openid-configuration",
        stage.issuer.trim_end_matches('/')
    );
    let response = crate::http::client()
        .get(&url)
        .call()
        .map_err(|e| BrokerError::Unreachable(e.to_string()))?;
    super::json(response).map_err(BrokerError::Unreachable)
}

/// Signs in through the system browser `host` opens, and gives the tokens of the sign-in.
pub fn sign_in(
    host: &dyn Host,
    stage: &Stage,
    endpoints: &Endpoints,
) -> Result<Tokens, BrokerError> {
    let pkce = Pkce::new().map_err(|e| BrokerError::Browser(e.to_string()))?;
    let listener =
        TcpListener::bind("127.0.0.1:0").map_err(|e| BrokerError::Browser(e.to_string()))?;
    let port = listener
        .local_addr()
        .map_err(|e| BrokerError::Browser(e.to_string()))?
        .port();
    let redirect = format!("http://127.0.0.1:{port}/callback");
    let mut url = url::Url::parse(&endpoints.authorization_endpoint)
        .map_err(|e| BrokerError::Unreachable(e.to_string()))?;
    url.query_pairs_mut()
        .append_pair("response_type", "code")
        .append_pair("client_id", &stage.client_id)
        .append_pair("redirect_uri", &redirect)
        .append_pair("scope", SCOPES)
        .append_pair("state", &pkce.state)
        .append_pair("code_challenge", &pkce.challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("resource", &stage.resource)
        .append_pair("prompt", "consent");
    host.open_browser(url.as_str()).map_err(|e| {
        BrokerError::Browser(format!("the system browser could not be opened: {e}"))
    })?;
    let code = callback(&listener, &pkce.state)?;
    let tokens = token(
        endpoints,
        &[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", &redirect),
            ("client_id", &stage.client_id),
            ("code_verifier", &pkce.verifier),
            ("resource", &stage.resource),
        ],
    )?;
    if tokens.refresh_token.is_none() {
        return Err(BrokerError::Refused(
            "the broker granted no refresh token (offline_access)".to_owned(),
        ));
    }
    Ok(tokens)
}

/// A new access token for `refresh`, and the refresh token that replaces it when the broker
/// rotates it. A refresh token the broker no longer takes is [`BrokerError::Refused`].
pub fn refresh(stage: &Stage, endpoints: &Endpoints, refresh: &str) -> Result<Tokens, BrokerError> {
    refresh_as(stage, endpoints, &stage.client_id, refresh, None)
}

/// [`refresh`] as the client `client_id`, such as a session's `nexus-flow-agent`, with the DPoP
/// proof `dpop` (RFC 9449) when the refresh token is bound to a key.
pub fn refresh_as(
    stage: &Stage,
    endpoints: &Endpoints,
    client_id: &str,
    refresh: &str,
    dpop: Option<&str>,
) -> Result<Tokens, BrokerError> {
    token_with(
        endpoints,
        &[
            ("grant_type", "refresh_token"),
            ("refresh_token", refresh),
            ("client_id", client_id),
            ("resource", &stage.resource),
        ],
        dpop,
    )
}

/// Revokes `refresh` at the broker, where the broker has a revocation endpoint and can be
/// reached; a revocation that fails is not an error, since the token leaves the key store anyway.
pub fn revoke(stage: &Stage, endpoints: &Endpoints, refresh: &str) {
    revoke_as(endpoints, &stage.client_id, refresh);
}

/// [`revoke`] as the client `client_id` (RFC 7009), with no client secret; whether the broker
/// took the revocation.
pub fn revoke_as(endpoints: &Endpoints, client_id: &str, refresh: &str) -> bool {
    let Some(endpoint) = &endpoints.revocation_endpoint else {
        return false;
    };
    crate::http::client()
        .post(endpoint)
        .send_form(&[
            ("token", refresh),
            ("token_type_hint", "refresh_token"),
            ("client_id", client_id),
        ])
        .is_ok()
}

/// Posts `form` to the token endpoint. An OAuth error is [`BrokerError::Refused`] with its code.
pub(super) fn token(endpoints: &Endpoints, form: &[(&str, &str)]) -> Result<Tokens, BrokerError> {
    token_with(endpoints, form, None)
}

/// [`token`] with the DPoP proof `dpop` in the `DPoP` header (RFC 9449, 4.1), when there is one.
pub(super) fn token_with(
    endpoints: &Endpoints,
    form: &[(&str, &str)],
    dpop: Option<&str>,
) -> Result<Tokens, BrokerError> {
    let mut request = crate::http::client().post(&endpoints.token_endpoint);
    if let Some(proof) = dpop {
        request = request.set("DPoP", proof);
    }
    match request.send_form(form) {
        Ok(response) => super::json(response).map_err(BrokerError::Unreachable),
        Err(ureq::Error::Status(400 | 401, response)) => {
            let body: serde_json::Value = super::json(response).unwrap_or_default();
            let error = body["error"].as_str().unwrap_or("refused").to_owned();
            Err(BrokerError::Refused(error))
        }
        Err(e) => Err(BrokerError::Unreachable(e.to_string())),
    }
}

/// Waits on `listener` for the browser's request to `/callback` with `state`, answers it, and
/// gives its code.
fn callback(listener: &TcpListener, state: &str) -> Result<String, BrokerError> {
    listener
        .set_nonblocking(true)
        .map_err(|e| BrokerError::Browser(e.to_string()))?;
    let deadline = Instant::now() + WAIT;
    loop {
        match listener.accept() {
            Ok((stream, _)) => {
                if let Some(answer) = answer(stream, state) {
                    return answer;
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                if Instant::now() >= deadline {
                    return Err(BrokerError::Browser(
                        "the browser did not come back within five minutes".to_owned(),
                    ));
                }
                thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(BrokerError::Browser(e.to_string())),
        }
    }
}

/// Reads one request from the browser; `None` for a request that is not the callback, such as
/// one for a favicon, or a callback whose state is not ours.
fn answer(mut stream: TcpStream, state: &str) -> Option<Result<String, BrokerError>> {
    let _ = stream.set_nonblocking(false);
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut line = String::new();
    BufReader::new(&stream).read_line(&mut line).ok()?;
    let target = line.split(' ').nth(1)?;
    let url = url::Url::parse(&format!("http://127.0.0.1{target}")).ok()?;
    if url.path() != "/callback" {
        let _ = stream
            .write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
        return None;
    }
    let get = |name: &str| {
        url.query_pairs()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.into_owned())
    };
    if get("state").as_deref() != Some(state) {
        let _ = stream.write_all(
            b"HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
        );
        return None;
    }
    let (page, result) = match (get("code"), get("error")) {
        (Some(code), None) => (
            "You are signed in to manufakt.io. You can close this tab.",
            Ok(code),
        ),
        (_, error) => (
            "The sign-in did not finish. You can close this tab.",
            Err(BrokerError::Refused(
                error.unwrap_or_else(|| "no code".to_owned()),
            )),
        ),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 200 OK\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{page}",
        page.len()
    );
    Some(result)
}
