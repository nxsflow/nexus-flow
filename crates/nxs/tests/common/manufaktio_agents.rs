//! The fake broker's grants for agent sessions (RFC 0011, "Role sessions sign in on pm's grant";
//! central-infra's CEN-75 and CEN-123, as NXS-463 carries their contract):
//!
//! - `GET /oidc/agents/pm-grant`, with pm's own bearer, answers `{pm_grant, expires_at}`;
//! - `POST /oidc/device/auth` with `pm_grant=<ref>` asks a device code under that pm grant, which
//!   polls `authorization_pending` until pm confirms it;
//! - `POST /oidc/agents/sessions/confirm`, form `user_code`, with pm's bearer, answers
//!   `{session_name, session_id, expires_at}`; `invalid_grant` for a code that is unknown, used or
//!   not bound to this pm, `session_limit_reached` at the cap of live sessions;
//! - `POST /oidc/agents/sessions/revoke`, form `session_id=<id>` or `all=true`, with pm's bearer,
//!   answers `{revoked: n}`, idempotent; it can be made to answer 500 first;
//! - a bearer that is not a live pm grant's access token, a session's included, is 401
//!   `invalid_token`.
//!
//! A session grant ends with its pm grant: once pm's grant ended, the session's refresh is
//! `invalid_grant`. pm's grant ends when its refresh token is revoked (RFC 7009) or when a test
//! ends it.

use std::collections::BTreeMap;

use serde_json::json;

use super::{Request, Response, State};

/// The grant a token belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grant {
    /// pm's own grant, by its reference.
    Pm(String),
    /// A role session's grant, by its session id.
    Session(String),
}

/// A role session's grant under a pm grant.
#[derive(Debug, Clone)]
pub struct SessionGrant {
    pub pm: String,
    pub session_name: String,
    pub live: bool,
}

/// A device code asked for under a pm grant.
#[derive(Debug, Clone)]
pub struct BoundCode {
    pub pm: String,
    pub user_code: String,
    pub session_name: String,
    /// The session id pm's confirmation gave it.
    pub confirmed: Option<String>,
}

/// What the fake knows of the grants of agent sessions, and how it answers.
#[derive(Debug)]
pub struct Agents {
    /// The grant each access and refresh token belongs to.
    pub grant_of: BTreeMap<String, Grant>,
    /// Every pm grant, by its reference, and whether it is live.
    pub pm_grants: BTreeMap<String, bool>,
    pub sessions: BTreeMap<String, SessionGrant>,
    /// Device codes asked for under a pm grant, by device code.
    pub codes: BTreeMap<String, BoundCode>,
    /// How many live session grants a pm grant holds at most.
    pub limit: usize,
    /// Whether the cap is answered at the device authorization request too, not only at the
    /// confirmation.
    pub limit_at_device: bool,
    /// How many revocation requests answer 500 before one is served.
    pub revoke_failures: u32,
    /// The bearer of every `pm-grant` request.
    pub grant_requests: Vec<Option<String>>,
    /// Every confirmation, as its bearer and form.
    pub confirms: Vec<(Option<String>, BTreeMap<String, String>)>,
    /// Every revocation of session grants, as its bearer and form.
    pub revokes: Vec<(Option<String>, BTreeMap<String, String>)>,
    next: u64,
}

impl Default for Agents {
    fn default() -> Self {
        Agents {
            grant_of: BTreeMap::new(),
            pm_grants: BTreeMap::new(),
            sessions: BTreeMap::new(),
            codes: BTreeMap::new(),
            limit: 20,
            limit_at_device: false,
            revoke_failures: 0,
            grant_requests: Vec::new(),
            confirms: Vec::new(),
            revokes: Vec::new(),
            next: 0,
        }
    }
}

impl Agents {
    /// Ends every pm grant, as when they run out: their sessions' refreshes fail from now on.
    pub fn end_pm_grants(&mut self) {
        for live in self.pm_grants.values_mut() {
            *live = false;
        }
    }

    /// The live session grants under the pm grant `pm`.
    pub fn live_sessions(&self, pm: &str) -> usize {
        self.sessions
            .values()
            .filter(|s| s.pm == pm && s.live)
            .count()
    }

    /// Whether the grant of `token` is live; a token of no known grant is.
    pub fn live(&self, token: &str) -> bool {
        match self.grant_of.get(token) {
            Some(Grant::Pm(pm)) => self.pm_grants.get(pm) == Some(&true),
            Some(Grant::Session(id)) => self
                .sessions
                .get(id)
                .is_some_and(|s| s.live && self.pm_grants.get(&s.pm) == Some(&true)),
            None => true,
        }
    }

    /// The grant the tokens `access` and `refresh` belong to: the one of `parent` for a refresh,
    /// the confirmed session's for a bound device code, or a new pm grant for any other device
    /// code.
    pub fn issued(&mut self, parent: Parent<'_>, access: &str, refresh: &str) {
        let grant = match parent {
            Parent::Refresh(old) => match self.grant_of.get(old) {
                Some(grant) => grant.clone(),
                None => return,
            },
            Parent::DeviceCode(code) => match self.codes.remove(code) {
                Some(BoundCode {
                    confirmed: Some(id),
                    ..
                }) => Grant::Session(id),
                Some(_) => return,
                None => {
                    self.next += 1;
                    let reference = format!("{:A>43}", format!("pmgrant{}", self.next));
                    self.pm_grants.insert(reference.clone(), true);
                    Grant::Pm(reference)
                }
            },
            Parent::Other => return,
        };
        self.grant_of.insert(access.to_owned(), grant.clone());
        self.grant_of.insert(refresh.to_owned(), grant);
    }

    /// Whether the device code `code` waits for pm's confirmation.
    pub fn pending(&self, code: &str) -> bool {
        self.codes.get(code).is_some_and(|c| c.confirmed.is_none())
    }

    /// RFC 7009 revoked `token`: a pm grant's refresh token ends the pm grant, a session's its
    /// own grant.
    pub fn revoked(&mut self, token: &str) {
        match self.grant_of.get(token).cloned() {
            Some(Grant::Pm(pm)) => {
                self.pm_grants.insert(pm, false);
            }
            Some(Grant::Session(id)) => {
                if let Some(session) = self.sessions.get_mut(&id) {
                    session.live = false;
                }
            }
            None => {}
        }
    }
}

/// What a token request turned into tokens.
pub enum Parent<'a> {
    Refresh(&'a str),
    DeviceCode(&'a str),
    Other,
}

/// The live pm grant whose access token `bearer` is; `None` for any other bearer.
fn pm_of(state: &State, bearer: Option<&str>) -> Option<String> {
    let bearer = bearer?;
    if !state.access.contains(bearer) {
        return None;
    }
    match state.agents.grant_of.get(bearer) {
        Some(Grant::Pm(pm)) if state.agents.pm_grants.get(pm) == Some(&true) => Some(pm.clone()),
        _ => None,
    }
}

fn invalid_token() -> Response {
    Response::json(401, json!({"error": "invalid_token"}))
}

fn oauth(error: &str) -> Response {
    Response::json(400, json!({"error": error}))
}

/// `GET /oidc/agents/pm-grant`.
pub(super) fn pm_grant(request: &Request, state: &mut State) -> Response {
    state.agents.grant_requests.push(request.bearer.clone());
    match pm_of(state, request.bearer.as_deref()) {
        Some(pm) => Response::json(
            200,
            json!({"pm_grant": pm, "expires_at": "2027-01-27T10:00:00Z"}),
        ),
        None => invalid_token(),
    }
}

/// The part of `POST /oidc/device/auth` that names a pm grant: binds `code` to it, or refuses.
pub(super) fn bind(
    form: &BTreeMap<String, String>,
    code: &str,
    user_code: &str,
    state: &mut State,
) -> Option<Response> {
    let pm = form.get("pm_grant")?;
    let agents = &mut state.agents;
    if agents.pm_grants.get(pm) != Some(&true) {
        return Some(oauth("invalid_grant"));
    }
    if agents.limit_at_device && agents.live_sessions(pm) >= agents.limit {
        return Some(oauth("session_limit_reached"));
    }
    agents.codes.insert(
        code.to_owned(),
        BoundCode {
            pm: pm.clone(),
            user_code: user_code.to_owned(),
            session_name: form.get("session_name").cloned().unwrap_or_default(),
            confirmed: None,
        },
    );
    None
}

/// `POST /oidc/agents/sessions/confirm`.
pub(super) fn confirm(request: &Request, state: &mut State) -> Response {
    let form = super::form(&request.body);
    state
        .agents
        .confirms
        .push((request.bearer.clone(), form.clone()));
    let Some(pm) = pm_of(state, request.bearer.as_deref()) else {
        return invalid_token();
    };
    let agents = &mut state.agents;
    let given = form.get("user_code").cloned().unwrap_or_default();
    let found = agents
        .codes
        .iter()
        .find(|(_, c)| c.user_code == given && c.confirmed.is_none() && c.pm == pm)
        .map(|(code, _)| code.clone());
    let Some(code) = found else {
        return oauth("invalid_grant");
    };
    if agents.live_sessions(&pm) >= agents.limit {
        return oauth("session_limit_reached");
    }
    agents.next += 1;
    let id = format!("{:S>43}", format!("session{}", agents.next));
    let bound = agents.codes.get_mut(&code).expect("found above");
    bound.confirmed = Some(id.clone());
    let session_name = bound.session_name.clone();
    agents.sessions.insert(
        id.clone(),
        SessionGrant {
            pm,
            session_name: session_name.clone(),
            live: true,
        },
    );
    Response::json(
        200,
        json!({"session_name": session_name, "session_id": id, "expires_at": "2027-01-27T10:00:00Z"}),
    )
}

/// `POST /oidc/agents/sessions/revoke`.
pub(super) fn revoke(request: &Request, state: &mut State) -> Response {
    let form = super::form(&request.body);
    state
        .agents
        .revokes
        .push((request.bearer.clone(), form.clone()));
    if state.agents.revoke_failures > 0 {
        state.agents.revoke_failures -= 1;
        return Response::json(500, json!({"error": "server_error"}));
    }
    let Some(pm) = pm_of(state, request.bearer.as_deref()) else {
        return invalid_token();
    };
    let agents = &mut state.agents;
    let mut revoked = 0;
    let mut end = |session: &mut SessionGrant| {
        if session.pm == pm && session.live {
            session.live = false;
            revoked += 1;
        }
    };
    match (form.get("session_id"), form.get("all").map(String::as_str)) {
        (Some(id), None) => {
            if let Some(session) = agents.sessions.get_mut(id) {
                end(session);
            }
        }
        (None, Some("true")) => agents.sessions.values_mut().for_each(end),
        _ => return oauth("invalid_request"),
    }
    Response::json(200, json!({ "revoked": revoked }))
}

/// The session id of the live session grant named `session_name`, for tests.
pub fn session_id_named(agents: &Agents, session_name: &str) -> Option<String> {
    agents
        .sessions
        .iter()
        .find(|(_, s)| s.session_name == session_name && s.live)
        .map(|(id, _)| id.clone())
}
