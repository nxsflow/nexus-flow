//! The session's link and the account the page signs for it (RFC 0012, "The session's link",
//! "The account, signed for the session"; NXS-606).
//!
//! The link opens manufakt.io's session page, `<connect>/session`, with everything after `#`: the
//! fragment, which the browser sends to no server. `key` is 32 random bytes the session draws for
//! the run and keeps in memory only. The page signs the identity of the account it is a device of
//! under that key, and manufakt.io's backend keeps the result under `id`. The backend carries it
//! but cannot write one, since it never sees `key`.

use std::net::IpAddr;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use nexus_flow_facade::RepositoryOrigin;

use crate::manufaktio::connect::{constant_time_eq, hmac};

/// What the signed text starts with.
const SIGNED_PREFIX: &str = "nexus-flow-session-v1\n";

/// What `id` is computed over.
const ID_INPUT: &str = "nexus-flow-session-id-v1";

/// The one role in which an agent joins the person's account (RFC 0001, "Members").
const ROLE: &str = "pm";

/// A run's key: 32 random bytes, never written anywhere but the link.
pub struct Key([u8; 32]);

impl Key {
    /// Draws a new key from the operating system's random source.
    pub fn draw() -> Result<Key, getrandom::Error> {
        let mut key = [0u8; 32];
        getrandom::fill(&mut key)?;
        Ok(Key(key))
    }

    /// The key, base64url without padding, as the link carries it.
    fn encoded(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.0)
    }

    /// The `id` the backend keeps the signed identity under: the first 16 bytes of HMAC-SHA256
    /// under the key over `nexus-flow-session-id-v1`, base64url without padding.
    pub fn id(&self) -> String {
        URL_SAFE_NO_PAD.encode(&hmac(&self.0, ID_INPUT.as_bytes())[..16])
    }

    /// Whether `sig` is the page's signature of the account `identity` for the session whose
    /// member id is `member` and whose device code is `code`: HMAC-SHA256 under the key over
    /// `nexus-flow-session-v1`, a line feed and `identity=<identity>&member=<member>&code=<code>`,
    /// an absent code written empty, compared in constant time. An identity that is not 64
    /// lowercase hex digits never holds.
    pub fn holds(&self, identity: &str, member: &str, code: Option<&str>, sig: &str) -> bool {
        if !is_identity(identity) {
            return false;
        }
        let signed = format!(
            "{SIGNED_PREFIX}identity={identity}&member={member}&code={}",
            code.unwrap_or_default()
        );
        let expected = URL_SAFE_NO_PAD.encode(hmac(&self.0, signed.as_bytes()));
        constant_time_eq(expected.as_bytes(), sig.as_bytes())
    }
}

/// What the session's link names.
pub struct Link<'a> {
    /// The stage's connect page, `https://app.<stage>.manufakt.io/connect`.
    pub connect: &'a str,
    /// The device code's `user_code`, when the session asked for one.
    pub code: Option<&'a str>,
    /// The member id of the session's database waiting to be paired.
    pub member: &'a str,
    /// The checkout's origin.
    pub origin: &'a RepositoryOrigin,
    /// The space the checkout's `nexus-flow.toml` names, if any.
    pub space: Option<&'a str>,
    /// The session's name, as the device code request sends it.
    pub session_name: &'a str,
    pub key: &'a Key,
}

impl Link<'_> {
    /// The link: `<connect>/session#v=1&code=…&member=…&host=…&org=…&repo=…[&space=…]&role=pm&
    /// session=…&key=…`, each value percent-encoded, `code` left out when there is none.
    pub fn url(&self) -> String {
        let mut fields = vec![("v", "1".to_owned())];
        if let Some(code) = self.code {
            fields.push(("code", code.to_owned()));
        }
        fields.extend([
            ("member", self.member.to_owned()),
            ("host", self.origin.host.clone()),
            ("org", self.origin.org.clone()),
            ("repo", self.origin.repo.clone()),
        ]);
        if let Some(space) = self.space {
            fields.push(("space", space.to_owned()));
        }
        fields.extend([
            ("role", ROLE.to_owned()),
            ("session", self.session_name.to_owned()),
            ("key", self.key.encoded()),
        ]);
        let fragment: Vec<String> = fields
            .iter()
            .map(|(name, value)| format!("{name}={}", encode(value)))
            .collect();
        format!(
            "{}/session#{}",
            self.connect.trim_end_matches('/'),
            fragment.join("&")
        )
    }
}

/// Whether `origin` names a forge the page can show: its host is not this machine, which names a
/// proxy of the session's environment (RFC 0012, "How the browser checks the repository it
/// shows"). A private address stays allowed, since a team's own forge can have one.
pub fn on_a_forge(origin: &RepositoryOrigin) -> bool {
    let host = origin.host.as_str();
    if host == "localhost" || host.ends_with(".localhost") {
        return false;
    }
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    !bare
        .parse::<IpAddr>()
        .is_ok_and(|ip| ip.is_loopback() || ip.is_unspecified())
}

/// `value` percent-encoded: every byte but the unreserved characters of RFC 3986 as `%XX`.
fn encode(value: &str) -> String {
    value
        .bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// Whether `identity` is an account's identity: 64 lowercase hex digits.
fn is_identity(identity: &str) -> bool {
    identity.len() == 64
        && identity
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}
