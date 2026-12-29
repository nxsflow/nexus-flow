//! The device authorization grant (RFC 8628) as central-infra's broker offers it to agent
//! sessions, through its client `nexus-flow-agent` (RFC 0011, "Signing in with a device code";
//! CEN-72): [`authorize`] asks for a device code with the scope `app:api`, the stage's API as
//! `resource` and the session's name, and [`poll`] asks the token endpoint once whether the person
//! confirmed it.

use serde::Deserialize;

use super::broker::{self, BrokerError, Endpoints, TokenError, Tokens};
use super::Stage;

/// The broker's public client for agent sessions, on every stage; it has no secret.
pub const AGENT_CLIENT: &str = "nexus-flow-agent";

/// The only scope `nexus-flow-agent` takes.
pub const SCOPE: &str = "app:api";

/// The grant type of a poll (RFC 8628, 3.4).
const DEVICE_CODE: &str = "urn:ietf:params:oauth:grant-type:device_code";

/// How many seconds before the code's end by the session's clock an `invalid_grant` still counts
/// as the code having ended: the session counts the code's life from the broker's answer, a little
/// after the broker started it.
const EXPIRY_SKEW: u64 = 5;

/// central-infra's `error_description` of an `access_denied` for a person without
/// `manufaktio:member` (CEN-119); any other `access_denied` is the person cancelling.
const NOT_A_MEMBER: &str = "account is not a member of the group required by the client";

/// The longest session name the broker's confirm page takes, in characters.
const NAME_LIMIT: usize = 64;

/// What the broker gave for a device authorization request (RFC 8628, 3.2).
#[derive(Debug, Clone, Deserialize)]
pub struct DeviceAuthorization {
    /// The code that turns into tokens once the person confirms; never printed.
    pub device_code: String,
    pub user_code: String,
    pub verification_uri: String,
    #[serde(default)]
    pub verification_uri_complete: Option<String>,
    /// How long the code lasts, in seconds.
    pub expires_in: u64,
    /// How long to wait between two polls, in seconds; 5 when the broker says nothing.
    #[serde(default)]
    pub interval: Option<u64>,
}

/// What one poll found (RFC 8628, 3.5).
#[derive(Debug, Clone)]
pub enum Poll {
    /// The person confirmed: the tokens of the sign-in.
    Tokens(Tokens),
    /// `authorization_pending`: poll again.
    Pending,
    /// `slow_down`: poll again, five seconds slower.
    SlowDown,
    /// `access_denied`: the person cancelled.
    Denied,
    /// `expired_token`, or an `invalid_grant` at the code's end: the code ended.
    Expired,
    /// `access_denied` with central-infra's description for a person who is not a member of
    /// manufakt.io.
    NotAMember,
    /// `invalid_grant` before the code's end: the broker refused the code, for no reason it gave.
    Refused,
}

/// Asks `stage`'s broker for a device code for the session `session_name`; a role session asks
/// under pm's grant `pm_grant` (RFC 0011, "Role sessions sign in on pm's grant"; CEN-75).
pub fn authorize(
    stage: &Stage,
    endpoints: &Endpoints,
    session_name: &str,
    pm_grant: Option<&str>,
) -> Result<DeviceAuthorization, BrokerError> {
    let endpoint = endpoints
        .device_authorization_endpoint
        .as_deref()
        .ok_or_else(|| {
            BrokerError::Unreachable("the broker offers no device authorization grant".to_owned())
        })?;
    let mut form = vec![
        ("client_id", AGENT_CLIENT),
        ("scope", SCOPE),
        ("resource", stage.resource.as_str()),
        ("session_name", session_name),
    ];
    if let Some(grant) = pm_grant {
        form.push((super::agents::PM_GRANT, grant));
    }
    match crate::http::client().post(endpoint).send_form(&form) {
        Ok(response) => super::json(response).map_err(BrokerError::Unreachable),
        Err(ureq::Error::Status(400 | 401, response)) => {
            let body: serde_json::Value = super::json(response).unwrap_or_default();
            let error = body["error"].as_str().unwrap_or("refused").to_owned();
            Err(BrokerError::Refused(error))
        }
        Err(e) => Err(BrokerError::Unreachable(e.to_string())),
    }
}

/// Asks the token endpoint once whether the person confirmed `device_code`, with the DPoP proof
/// `dpop` that binds the grant's refresh token to the session's key (RFC 9449; NXS-539). The code
/// ends at `expires_at`, in seconds since the Unix epoch by the session's clock `now`: today's
/// broker answers an ended code with `invalid_grant` rather than `expired_token`, so an
/// `invalid_grant` from a few seconds before that on is [`Poll::Expired`] (NXS-629). An OAuth error
/// this grant does not name is [`BrokerError::Refused`].
pub fn poll(
    endpoints: &Endpoints,
    device_code: &str,
    dpop: Option<&str>,
    expires_at: u64,
    now: impl FnOnce() -> u64,
) -> Result<Poll, BrokerError> {
    let form = [
        ("grant_type", DEVICE_CODE),
        ("device_code", device_code),
        ("client_id", AGENT_CLIENT),
    ];
    match broker::token_described(endpoints, &form, dpop) {
        Ok(tokens) if tokens.refresh_token.is_some() => Ok(Poll::Tokens(tokens)),
        Ok(_) => Err(BrokerError::Refused(
            "the broker granted no refresh token".to_owned(),
        )),
        Err(TokenError::OAuth { error, description }) => match error.as_str() {
            "authorization_pending" => Ok(Poll::Pending),
            "slow_down" => Ok(Poll::SlowDown),
            "access_denied" if description.as_deref() == Some(NOT_A_MEMBER) => Ok(Poll::NotAMember),
            "access_denied" => Ok(Poll::Denied),
            "expired_token" => Ok(Poll::Expired),
            "invalid_grant" if now() + EXPIRY_SKEW >= expires_at => Ok(Poll::Expired),
            "invalid_grant" => Ok(Poll::Refused),
            _ => Err(BrokerError::Refused(error)),
        },
        Err(TokenError::Broker(e)) => Err(e),
    }
}

/// The name the broker's confirm page shows for a session: `nxs session <role>[ <ticket>] on
/// <host>`, without control characters, cut to the broker's 64 characters.
pub fn session_name(role: Option<&str>, ticket: Option<&str>, host: &str) -> String {
    let name = [Some("nxs session"), role, ticket, Some("on"), Some(host)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" ");
    name.chars()
        .filter(|c| !c.is_control())
        .take(NAME_LIMIT)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::session_name;

    #[test]
    fn a_session_name_names_the_role_the_ticket_and_the_host() {
        assert_eq!(
            session_name(Some("coder"), Some("NXS-42"), "runner-7f3a"),
            "nxs session coder NXS-42 on runner-7f3a"
        );
        assert_eq!(
            session_name(Some("pm"), None, "runner-7f3a"),
            "nxs session pm on runner-7f3a"
        );
        assert_eq!(session_name(None, None, "box"), "nxs session on box");
    }

    #[test]
    fn a_session_name_loses_its_control_characters_and_is_cut_to_64() {
        assert_eq!(
            session_name(Some("co\u{7}der"), None, "host\nname"),
            "nxs session coder on hostname"
        );
        let long = "h".repeat(100);
        assert_eq!(session_name(Some("pm"), None, &long).chars().count(), 64);
    }
}
