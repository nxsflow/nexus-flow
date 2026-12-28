//! central-infra's grants for the sessions pm starts (RFC 0011, "Role sessions sign in on pm's
//! grant"; CEN-75, and CEN-123's revocation), the HTTP seam `nxs sign-in --grant`, `--confirm`,
//! `nxs member remove` and pm's `nxs session end` call through. Every call carries pm's own access
//! token as `Authorization: Bearer`, under `<issuer>/oidc/agents`:
//!
//! - [`pm_grant`]: `GET pm-grant`, the non-secret reference of pm's grant;
//! - [`confirm`]: `POST sessions/confirm`, form `user_code`, pm's confirmation of a role session's
//!   code, which gives the session's name and `session_id`, a non-secret hash of its grant;
//! - [`revoke`]: `POST sessions/revoke`, form `session_id` or `all=true`, which ends session grants
//!   under pm's and answers how many it ended; idempotent.
//!
//! A role session asks for its own code under pm's grant through the device authorization request
//! with [`PM_GRANT`] ([`super::device_code::authorize`]).

use std::fmt;

use serde::Deserialize;

use super::Stage;

/// The device authorization request's parameter that names pm's grant (CEN-75).
pub const PM_GRANT: &str = "pm_grant";

/// The broker's OAuth error past the cap of session grants under one pm grant (CEN-75).
pub const SESSION_LIMIT: &str = "session_limit_reached";

/// How many session grants one pm grant holds at most (RFC 0011).
pub const CAP: usize = 20;

/// Why a call under `<issuer>/oidc/agents` gave no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentsError {
    /// 401 `invalid_token`: the bearer is not a live pm grant's access token, a session's own
    /// included.
    InvalidToken,
    /// 400 with an OAuth error, such as `invalid_grant` or `session_limit_reached`.
    OAuth(String),
    /// 500 `server_error`: worth another try.
    Server(String),
    /// The broker could not be reached, or did not answer as the contract has it.
    Unreachable(String),
}

impl fmt::Display for AgentsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            AgentsError::InvalidToken => write!(
                f,
                "the broker did not take pm's access token (invalid_token)"
            ),
            AgentsError::OAuth(error) => write!(f, "the broker refused ({error})"),
            AgentsError::Server(e) => write!(f, "the broker failed ({e})"),
            AgentsError::Unreachable(e) => write!(f, "the sign-in broker cannot be reached: {e}"),
        }
    }
}

/// What `GET pm-grant` answers.
#[derive(Debug, Clone, Deserialize)]
pub struct PmGrant {
    pub pm_grant: String,
}

/// What `POST sessions/confirm` answers.
#[derive(Debug, Clone, Deserialize)]
pub struct Confirmed {
    pub session_name: String,
    pub session_id: String,
    /// When the session grant ends at the latest, in seconds since the Unix epoch; any other
    /// form is not read.
    #[serde(default)]
    pub expires_at: Option<serde_json::Value>,
}

/// Which session grants [`revoke`] ends.
#[derive(Debug, Clone, Copy)]
pub enum Revoke<'a> {
    /// The one whose `session_id` this is.
    Session(&'a str),
    /// Every one under pm's grant.
    All,
}

#[derive(Deserialize)]
struct Revoked {
    revoked: u64,
}

/// The reference of the grant whose access token is `access`.
pub fn pm_grant(stage: &Stage, access: &str) -> Result<PmGrant, AgentsError> {
    let request = crate::http::client()
        .get(&url(stage, "pm-grant"))
        .set("Authorization", &format!("Bearer {access}"));
    answer(request.call())
}

/// Confirms the role session's `user_code` with pm's access token `access`.
pub fn confirm(stage: &Stage, access: &str, user_code: &str) -> Result<Confirmed, AgentsError> {
    post(
        stage,
        access,
        "sessions/confirm",
        &[("user_code", user_code)],
    )
}

/// Ends the session grants `which` names under the grant of `access`, once; how many it ended.
pub fn revoke(stage: &Stage, access: &str, which: Revoke<'_>) -> Result<u64, AgentsError> {
    let form = match which {
        Revoke::Session(id) => [("session_id", id)],
        Revoke::All => [("all", "true")],
    };
    post::<Revoked>(stage, access, "sessions/revoke", &form).map(|r| r.revoked)
}

fn url(stage: &Stage, path: &str) -> String {
    format!("{}/oidc/agents/{path}", stage.issuer.trim_end_matches('/'))
}

fn post<T: serde::de::DeserializeOwned>(
    stage: &Stage,
    access: &str,
    path: &str,
    form: &[(&str, &str)],
) -> Result<T, AgentsError> {
    let request = crate::http::client()
        .post(&url(stage, path))
        .set("Authorization", &format!("Bearer {access}"));
    answer(request.send_form(form))
}

fn answer<T: serde::de::DeserializeOwned>(
    result: Result<ureq::Response, ureq::Error>,
) -> Result<T, AgentsError> {
    match result {
        Ok(response) => super::json(response).map_err(AgentsError::Unreachable),
        Err(ureq::Error::Status(status, response)) => {
            let body: serde_json::Value = super::json(response).unwrap_or_default();
            let error = body["error"].as_str().unwrap_or_default().to_owned();
            Err(match status {
                401 => AgentsError::InvalidToken,
                400 => AgentsError::OAuth(if error.is_empty() {
                    "refused".to_owned()
                } else {
                    error
                }),
                500..=599 => AgentsError::Server(format!("{status} {error}").trim().to_owned()),
                _ => AgentsError::Unreachable(format!("it answered {status}")),
            })
        }
        Err(e) => Err(AgentsError::Unreachable(e.to_string())),
    }
}
