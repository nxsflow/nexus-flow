//! `nxs session request-pairing` on manufakt.io's page (RFC 0012, "A cloud session starts a
//! project"; RFC 0011's lines "On manufakt.io's page"; NXS-606), for a checkout whose
//! `nexus-flow.toml` names no account.
//!
//! The command prints the link the person opens at once, in an `open` line. The link names the
//! checkout's origin, the space `nexus-flow.toml` names, the role `pm`, the session's name and
//! member id, and a key drawn for this run (see [`link`](super::link)). It then asks manufakt.io's
//! backend with the session's bearer, every few seconds, for the account the page signed under
//! that key (`sessionAccountApi.take({ id })`, `{ identity, sig }` or 404). It ignores an answer
//! whose `sig` does not hold, and takes that identity, and no other, for its request: the backend's
//! own `relayApi.accountIdentity` chooses nothing. It posts its request to that account's mailbox
//! (NoCentralDB 0.7's challenge and answer), prints `waiting` with the account, `challenged` with
//! the session's two words at the positions the page drew, and `paired` with the member and the
//! spaces it holds. No `confirm` line follows: the session joined the account the page signed.
//!
//! A checkout without an origin on a forge is `validation` before any link. No signed identity
//! before `--timeout` or [`WAIT`] runs out is `timeout`, with nothing posted.

use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use nexus_flow_facade::{Error, Options, PairingEvent, SessionFiles, SessionId};
use serde::Serialize;
use serde_json::{json, Value};

use super::link::{on_a_forge, Key, Link};
use super::{signed_in, write};
use crate::block_on::block_on;
use crate::cmd::sign_in_device;
use crate::cmd::sync::{rfc3339, session_engine};
use crate::error::{CliError, Kind};
use crate::manufaktio::backend::BackendError;
use crate::manufaktio::session::seconds;
use crate::manufaktio::session_tokens::SessionSigned;
use crate::manufaktio::tokens::{Bearer, CallError};
use crate::manufaktio::Host;

/// How long the session waits for the signed identity when `--timeout` says nothing: as long as
/// manufakt.io's backend keeps it (RFC 0012, "The account, signed for the session").
const WAIT: Duration = Duration::from_secs(15 * 60);

/// How long the session waits between two questions to the backend.
const POLL: Duration = Duration::from_secs(2);

/// One line of `nxs session request-pairing` on the page, with its keys in the order RFC 0011
/// lists them.
#[derive(Debug, Serialize)]
#[serde(untagged)]
enum Line {
    Open {
        session: String,
        state: &'static str,
        pair_url: String,
        until: String,
    },
    Waiting {
        session: String,
        state: &'static str,
        account_identity: String,
        until: String,
    },
    Challenged {
        session: String,
        state: &'static str,
        positions: [usize; 2],
        words: [String; 2],
    },
    Paired {
        session: String,
        state: &'static str,
        member: String,
        spaces: Vec<String>,
    },
}

/// Runs the page's way in `dir` as pm's session `id`, whose files are `files`, writing its lines to `out` as they
/// come.
pub fn run(
    dir: &Path,
    host: Arc<dyn Host>,
    options: Options,
    (id, files): (&SessionId, &SessionFiles),
    timeout: Option<u64>,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let origin = nexus_flow_facade::checkout_origin(dir)
        .filter(on_a_forge)
        .ok_or_else(|| CliError {
            kind: Kind::Validation,
            msg: "a project started from a session needs a remote named origin on a forge, such as github.com: add it with git remote add origin <url>, then ask again".to_owned(),
        })?;
    let signed = signed_in(&host, files)?;
    let engine = session_engine(dir, &host, Some(&options))?;
    let member = engine.member_id();
    let session = id.to_string();
    let space = nexus_flow_facade::repository_space(dir)?;
    let name = sign_in_device::session_name(dir, files, host.as_ref());
    let key = Key::draw().map_err(|e| CliError {
        kind: Kind::Io,
        msg: format!("the link's key: {e}"),
    })?;
    let link = Link {
        connect: &signed.stage().connect,
        code: None,
        member: &member,
        origin: &origin,
        space: space.as_deref(),
        session_name: &name,
        key: &key,
    };
    let began = host.now();
    let wait = timeout.map_or(WAIT, |t| Duration::from_secs(t).min(WAIT));
    write(
        out,
        &Line::Open {
            session: session.clone(),
            state: "open",
            pair_url: link.url(),
            until: rfc3339(seconds(began + wait)),
        },
    );
    let identity = signed_account(host.as_ref(), &signed, &key, &member, began + wait)?;
    let remaining = timeout.map(|t| {
        let spent = host.now().duration_since(began).unwrap_or_default();
        Duration::from_secs(t).saturating_sub(spent)
    });
    block_on(async {
        let mut requested = engine
            .request_pairing(&identity, remaining)
            .await
            .map_err(CliError::from)?;
        let mut paired = None;
        while let Some(event) = requested.next().await {
            let line = match event.map_err(|e| CliError::from(Error::Pairing(e)))? {
                PairingEvent::Waiting(w) => Line::Waiting {
                    session: w.session.to_string(),
                    state: "waiting",
                    account_identity: identity.clone(),
                    until: w.until,
                },
                PairingEvent::Challenged { session, challenge } => Line::Challenged {
                    session: session.to_string(),
                    state: "challenged",
                    positions: challenge.positions,
                    words: challenge.words,
                },
                PairingEvent::Paired(p) => {
                    paired = Some(p.member);
                    continue;
                }
            };
            write(out, &line);
        }
        drop(requested);
        if let Some(member) = paired {
            let spaces = engine.spaces().await.map_err(CliError::from)?;
            write(
                out,
                &Line::Paired {
                    session,
                    state: "paired",
                    member,
                    spaces: spaces.iter().map(ToString::to_string).collect(),
                },
            );
        }
        Ok(())
    })
}

/// The account the page signed for the session whose member id is `member` under `key`, from
/// manufakt.io's backend: asked every [`POLL`] until `until`, then `timeout`. An answer whose
/// `sig` does not hold is ignored, as is a backend that cannot be reached for a while.
fn signed_account(
    host: &dyn Host,
    signed: &SessionSigned,
    key: &Key,
    member: &str,
    until: SystemTime,
) -> Result<String, CliError> {
    let args = [json!({ "id": key.id() })];
    loop {
        match signed.call("sessionAccountApi.take", &args) {
            Ok(answer) => {
                if let Some(identity) = holding(&answer, key, member) {
                    return Ok(identity);
                }
            }
            Err(CallError::Backend(BackendError::Status(404, _)))
            | Err(CallError::Backend(BackendError::Unreachable(_))) => {}
            Err(CallError::Backend(BackendError::Status(status, _))) if status >= 500 => {}
            Err(CallError::SignInRequired(why)) => {
                return Err(CliError {
                    kind: Kind::SignInRequired,
                    msg: format!("{why}: run nxs sign-in --device, then ask again"),
                })
            }
            Err(e) => {
                return Err(CliError {
                    kind: Kind::Io,
                    msg: format!(
                        "manufakt.io's backend did not hand over the account the page signed: {e}"
                    ),
                })
            }
        }
        if host.now() + POLL > until {
            return Err(CliError {
                kind: Kind::Timeout,
                msg: "no account was signed for this session on manufakt.io's page in time: show the person the link again with a new nxs session request-pairing".to_owned(),
            });
        }
        host.sleep(POLL);
    }
}

/// The identity of `answer`, `{ identity, sig }`, when its `sig` holds under `key`.
fn holding(answer: &Value, key: &Key, member: &str) -> Option<String> {
    let identity = answer["identity"].as_str()?;
    let sig = answer["sig"].as_str()?;
    key.holds(identity, member, None, sig)
        .then(|| identity.to_owned())
}
