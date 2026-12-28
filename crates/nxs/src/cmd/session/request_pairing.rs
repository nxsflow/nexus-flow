//! `nxs session request-pairing [--timeout <seconds>] [--stage <stage>]` (RFC 0011, "Joining the person's account
//! without a scan"; NXS-575), through the seam's `Engine::request_pairing`: pm's session, waiting
//! to be paired and signed in to manufakt.io, takes the person's account identity from the
//! repository's committed `nexus-flow.toml` (`[sync] account`), which the owner wrote, and never
//! from the sign-in, so it seals its request to that account only and can join no other. The
//! stage's backend (`relayApi.accountIdentity`, with the session's bearer) must name the same
//! account: one that names another is `forbidden`, before anything is posted. It then posts its invitation to the account's pairing mailbox at the
//! stage's relay, and waits until a device of the account answered.
//!
//! It writes JSON lines as they come, in every output format, as `nxs request watch` does, since
//! an agent reads them from a background task: at once `waiting`, with when the request lapses;
//! once a device of the account challenged it `challenged`, with the two positions that device
//! drew and the session's words at them, which the agent shows the person to type into that device
//! (NoCentralDB 0.7, NXS-578); once the device accepted `paired`, with the session's
//! invitation, which now carries the account's certificate, as `nxs session complete-pairing`
//! prints it; and then `confirm`, with the fingerprint words of the account the session joined,
//! numbered (NXS-540's account check), which the person checks once per session with `nxs account
//! confirm-session` on a device of the account. The SDK keeps the request in this process only, so the command
//! runs until the request is answered, declined or lapsed, bounded by `--timeout`; a timeout that
//! runs out withdraws it, and so does SIGINT or SIGTERM while it waits, which ends the run with
//! `pairing_expired` and says that the request was withdrawn ([`crate::interrupt`]; NXS-632). A
//! request an earlier run left open, because its process ended without withdrawing it, makes the
//! run fail at once with `conflict`, before any link, naming when that request lapses
//! ([`left_open`]). Its errors are the RFC's: `pairing_declined`, `pairing_expired`,
//! `not_found` for a relay that holds no mailbox of the account or a backend that knows no
//! account, `forbidden` for a mailbox record that does not hold, `sign_in_required`, and
//! `validation` for a role session or no session at all.
//!
//! Every run also prints, first, the link of manufakt.io's page ([`page`]; RFC 0012, "A cloud
//! session starts a project"), where the person lets the session in. A checkout whose
//! `nexus-flow.toml` names no account waits for the account the page signs before it posts
//! anything; one that names an account posts at once, and a page that signs another account ends
//! the run with `forbidden`. Both need the checkout's origin on a forge.

mod challenged;
mod follow;
mod left_open;
mod link;
mod page;

use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use nexus_flow_facade::{
    DeviceSettings, Error, InitError, Options, PairingEvent, SessionFiles, SessionId,
};
use serde::Serialize;

use crate::account_check::{self, Word};
use crate::cmd::sign_in;
use crate::error::{CliError, Kind};
use crate::manufaktio::session::SessionSignIn;
use crate::manufaktio::session_tokens::SessionSigned;
use crate::manufaktio::tokens::{Bearer, CallError};
use crate::manufaktio::Host;

/// The variable that names the session the command runs as.
const NXS_SESSION: &str = "NXS_SESSION";

/// One line of `nxs session request-pairing`, with its keys in the order RFC 0011 lists them.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Line {
    Waiting {
        session: String,
        state: &'static str,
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
        invitation: String,
    },
    Confirm {
        session: String,
        state: &'static str,
        account_words: Vec<Word>,
        next: &'static str,
    },
}

/// What the `confirm` line tells the agent to hand the person.
const NEXT: &str = "show the person these words: on a device of their account they run nxs account confirm-session and type the words it asks for; if they do not match, the person stops this session and removes it from their account";

impl From<PairingEvent> for Line {
    fn from(event: PairingEvent) -> Self {
        match event {
            PairingEvent::Waiting(w) => Line::Waiting {
                session: w.session.to_string(),
                state: "waiting",
                until: w.until,
            },
            PairingEvent::Challenged { session, challenge } => Line::Challenged {
                session: session.to_string(),
                state: "challenged",
                positions: challenge.positions,
                words: challenge.words,
            },
            PairingEvent::Paired(p) => Line::Paired {
                session: p.session.to_string(),
                state: "paired",
                member: p.member,
                invitation: p.invitation,
            },
        }
    }
}

/// Runs `nxs session request-pairing` in `dir` as the session `NXS_SESSION` names, writing its
/// lines to `out` as they come.
pub fn run(
    dir: &Path,
    host: Arc<dyn Host>,
    options: Options,
    (timeout, stage): (Option<u64>, Option<String>),
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let (id, files) = pm_session(&options)?;
    let now = crate::cmd::sync::rfc3339(crate::manufaktio::session::seconds(host.now()));
    left_open::LeftOpen::of(&files.folder).check(&now)?;
    let stage = stage
        .map(|name| given_stage(dir, &host, &files, &name))
        .transpose()?;
    let committed = nexus_flow_facade::repository_account(dir)?;
    page::run(
        dir,
        host,
        options,
        (&id, &files),
        (committed, stage),
        timeout,
        out,
    )
}

/// The stage `--stage` names, one this build offers, as `nxs sync --stage` takes it: `validation`
/// for any other. A stage other than the one `nexus-flow.toml` names, or than the one the session
/// is signed in to, is `conflict`, since a session syncs through one stage.
fn given_stage(
    dir: &Path,
    host: &Arc<dyn Host>,
    files: &SessionFiles,
    name: &str,
) -> Result<crate::manufaktio::Stage, CliError> {
    let stage = sign_in::chosen(dir, host, Some(name))?;
    let conflict = |msg: String| CliError {
        kind: Kind::Conflict,
        msg,
    };
    if let Some(named) = nexus_flow_facade::repository_stage(dir)?.filter(|n| *n != stage.name) {
        return Err(conflict(format!(
            "nexus-flow.toml names manufakt.io's {named} stage, and --stage names {}: a session syncs through the stage its repository names; leave out --stage, or change [sync] stage in nexus-flow.toml",
            stage.name
        )));
    }
    let settings = DeviceSettings::read_file(&files.settings).map_err(Error::from)?;
    if let Some(signed) = settings.manufaktio.filter(|m| m.stage != stage.name) {
        return Err(conflict(format!(
            "this session is signed in to manufakt.io's {} stage, and --stage names {}: leave out --stage, or run nxs sign-out first to sign in to {} instead",
            signed.stage, stage.name, stage.name
        )));
    }
    Ok(stage)
}

/// Writes `line` to `out` as one JSON line.
fn write(out: &mut dyn Write, line: &impl Serialize) {
    let mut line = serde_json::to_string(line).expect("a line serializes");
    line.push('\n');
    // A reader that went away still leaves the request to be answered here.
    let _ = out.write_all(line.as_bytes()).and_then(|()| out.flush());
}

/// The `confirm` line of the session that just joined the account `identity`: its account's
/// fingerprint words, numbered. A session that holds another account than the one it asked is
/// refused, though the sealed request makes that impossible.
fn confirm(
    engine: &nexus_flow_facade::Engine,
    session: String,
    identity: &str,
) -> Result<Line, CliError> {
    if engine.account_identity().as_deref() != Some(identity) {
        return Err(CliError {
            kind: Kind::AccountNotConfirmed,
            msg: "this session holds another account than the one nexus-flow.toml names: stop the session and remove it from your account with nxs member remove".to_owned(),
        });
    }
    Ok(Line::Confirm {
        session,
        state: "confirm",
        account_words: account_check::all(engine)?,
        next: NEXT,
    })
}

/// The id and files of pm's session `NXS_SESSION` names, running; outside a session, and for a
/// role session, `validation`.
fn pm_session(options: &Options) -> Result<(SessionId, SessionFiles), CliError> {
    let id = std::env::var(NXS_SESSION).ok().filter(|v| !v.is_empty());
    let Some(id) = id else {
        return Err(CliError {
            kind: Kind::Validation,
            msg: format!("nxs session request-pairing asks to pair pm's session {NXS_SESSION} names, and {NXS_SESSION} is not set"),
        });
    };
    let id: SessionId = id
        .parse()
        .map_err(|e: nexus_flow_facade::NotASessionId| CliError {
            kind: Kind::Validation,
            msg: format!("{NXS_SESSION}: {e}"),
        })?;
    let files = SessionFiles::of(&options.data, &id);
    if !files.running() {
        return Err(Error::Open(InitError::NoSession {
            session: id,
            folder: files.folder,
        })
        .into());
    }
    if !files.is_agent() {
        return Err(
            Error::Pairing(nexus_flow_facade::SessionError::RoleSession { session: id }).into(),
        );
    }
    Ok((id, files))
}

/// The session's sign-in to the stage it syncs through, whose backend it asks with its bearer;
/// `sign_in_required` when it is signed in to none, or syncs through another relay.
fn signed_in(host: &Arc<dyn Host>, files: &SessionFiles) -> Result<SessionSigned, CliError> {
    let settings = DeviceSettings::read_file(&files.settings).map_err(Error::from)?;
    let (Some(manufaktio), Some(relay)) = (settings.manufaktio, settings.relay) else {
        return Err(required("this session is not signed in to manufakt.io"));
    };
    let stage = host
        .stage(&manufaktio.stage)
        .filter(|stage| stage.relay == relay.as_str())
        .ok_or_else(|| required("this session does not sync through the relay of a stage of manufakt.io it is signed in to"))?;
    Ok(SessionSigned::new(
        Arc::clone(host),
        stage,
        SessionSignIn::in_folder(&files.folder),
    ))
}

/// A session that must sign in first, for the reason `why`.
fn required(why: &str) -> CliError {
    CliError {
        kind: Kind::SignInRequired,
        msg: format!("{why}: run nxs sign-in --device, then ask again"),
    }
}

/// The person's account identity, from the backend of the stage the session is signed in to and
/// syncs through, with the session's bearer.
fn account_identity(host: &Arc<dyn Host>, files: &SessionFiles) -> Result<String, CliError> {
    let signed = signed_in(host, files)?;
    let answer = signed
        .call("relayApi.accountIdentity", &[])
        .map_err(|e| match e {
            CallError::SignInRequired(why) => required(&why),
            other => CliError {
                kind: Kind::Io,
                msg: format!(
                    "manufakt.io's backend did not say which account is the person's: {other}"
                ),
            },
        })?;
    sign_in::known(&answer)?.ok_or_else(|| CliError {
        kind: Kind::NotFound,
        msg: "manufakt.io knows no account of the person yet: a device of the person signs in first with nxs sign-in, which creates the account, then ask again".to_owned(),
    })
}
