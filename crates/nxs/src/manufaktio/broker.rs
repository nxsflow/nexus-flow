//! central-infra's broker (RFC 0001, "Sync", **Signing in to manufakt.io.**): its endpoints from
//! the issuer's discovery document, the token endpoint, the refresh of an access token, and the
//! revocation of a refresh token. A device signs in through manufakt.io's connect page, which
//! sends the browser through the broker's authorization code flow with `nxs`'s PKCE challenge to
//! its loopback ([`super::connect`], RFC 0012); a session signs in with the device authorization
//! grant (RFC 8628; [`super::device_code`]).

use std::fmt;

use serde::Deserialize;

use super::Stage;

/// The scopes `nxs` asks for: `offline_access` brings the refresh token, `app:api` the backend.
pub const SCOPES: &str = "openid email groups offline_access app:api";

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
    /// The OpenID ID token, which names the person.
    #[serde(default)]
    pub id_token: Option<String>,
}

impl Tokens {
    /// The email the ID token names the person by, to show them which account they signed in
    /// as. The token's signature is not checked: the name is only shown, never trusted.
    pub fn email(&self) -> Option<String> {
        use base64::Engine as _;
        let claims = self.id_token.as_deref()?.split('.').nth(1)?;
        let claims = base64::engine::general_purpose::URL_SAFE_NO_PAD
            .decode(claims.trim_end_matches('='))
            .ok()?;
        let claims: serde_json::Value = serde_json::from_slice(&claims).ok()?;
        claims.get("email")?.as_str().map(str::to_owned)
    }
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
pub(crate) fn token(endpoints: &Endpoints, form: &[(&str, &str)]) -> Result<Tokens, BrokerError> {
    token_with(endpoints, form, None)
}

/// [`token`] with the DPoP proof `dpop` in the `DPoP` header (RFC 9449, 4.1), when there is one.
pub(super) fn token_with(
    endpoints: &Endpoints,
    form: &[(&str, &str)],
    dpop: Option<&str>,
) -> Result<Tokens, BrokerError> {
    token_described(endpoints, form, dpop).map_err(BrokerError::from)
}

/// Why the token endpoint gave no tokens, keeping an OAuth error's description (RFC 6749, 5.2),
/// which tells central-infra's refusals of a device code apart (CEN-119).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum TokenError {
    /// An OAuth error: its code, and its `error_description` when the broker gave one.
    OAuth {
        error: String,
        description: Option<String>,
    },
    /// No OAuth error: the broker could not be reached or did not answer as one.
    Broker(BrokerError),
}

impl From<TokenError> for BrokerError {
    fn from(e: TokenError) -> Self {
        match e {
            TokenError::OAuth { error, .. } => BrokerError::Refused(error),
            TokenError::Broker(e) => e,
        }
    }
}

/// [`token_with`], with an OAuth error's description.
pub(super) fn token_described(
    endpoints: &Endpoints,
    form: &[(&str, &str)],
    dpop: Option<&str>,
) -> Result<Tokens, TokenError> {
    let mut request = crate::http::client().post(&endpoints.token_endpoint);
    if let Some(proof) = dpop {
        request = request.set("DPoP", proof);
    }
    match request.send_form(form) {
        Ok(response) => {
            super::json(response).map_err(|e| TokenError::Broker(BrokerError::Unreachable(e)))
        }
        Err(ureq::Error::Status(400 | 401, response)) => {
            let body: serde_json::Value = super::json(response).unwrap_or_default();
            Err(TokenError::OAuth {
                error: body["error"].as_str().unwrap_or("refused").to_owned(),
                description: body["error_description"].as_str().map(str::to_owned),
            })
        }
        Err(e) => Err(TokenError::Broker(BrokerError::Unreachable(e.to_string()))),
    }
}
