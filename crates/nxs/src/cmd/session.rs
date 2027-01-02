//! `nxs session start [--role pm --pairing]`, `nxs session complete-pairing <response>`, `nxs
//! session invitation` and `nxs session end` (RFC 0001, "Starting pm", "Starting a role session",
//! "Ending a session's member", "Public surfaces this RFC brings"), through the seam's
//! `Engine::session_start`, `session_start_pairing`, `session_complete_pairing`,
//! `session_invitation` and `session_end`.
//!
//! `start` prints `session`, `member` and `invitation`: the session's id, which `NXS_SESSION`
//! names to run as it, its member's id, which pm sees again once it adds the member (RFC 0001,
//! R16), and the invitation pm adds with `nxs member add`. It holds nothing secret. With `--role pm --pairing`
//! it starts pm's own session instead, opened for pairing into the account of the developer who
//! commissions it, and prints `pairing_request` in place of `invitation`: the request the
//! developer's device answers with `nxs member pair`. Both flags go together, and pm is the only
//! role that pairs.
//!
//! `complete-pairing` completes the pairing of the pm session `NXS_SESSION` names with that
//! device's response, and prints `session`, `member` and `invitation`, as `start` does: the
//! invitation now carries the account's certificate, and the device adds pm with `nxs member add
//! <invitation> --role pm`. A wrong response fails, and pm stays unpaired.
//!
//! `invitation` prints the invitation of the session `NXS_SESSION` names again, in the shape
//! `start` and `complete-pairing` print it, so a lost output costs no new pairing: the invitation
//! is derived from the session's own keys and database. pm still waiting to be paired has no
//! invitation yet, and is refused with `conflict` and told to run `complete-pairing` first.
//!
//! `end` ends the session `NXS_SESSION` names and prints `session`. It runs as that session, so
//! it opens the session's database from the environment, as `Engine::open` does, and never the
//! device's: a session's machine need not have one. Without `NXS_SESSION` it refuses, as
//! `complete-pairing` does. A session with a relay of its own leaves its spaces and waits until
//! the relay confirmed its writes, bounded by `--timeout <seconds>`; a wait that times out is
//! refused with `conflict`, and the database and keys are kept (NXS-310). A relay that refused the
//! session's writes keeps it too: `end` refuses with `refused`, naming each refused change and the
//! way out (NXS-475, NXS-477). `--discard-refused` ends it anyway, dropping only those changes, and
//! prints them under `dropped`; every other change no relay confirmed still keeps the session.
//! Since what it drops is lost for good, it asks twice: in a terminal it shows the refused changes
//! and asks again, and ends the session only on `yes`; with `--json` or without a terminal, where
//! it cannot ask, it needs `--yes` as well, and refuses with `validation` before it opens the
//! session without it.
//! A session signed in to manufakt.io with a device code revokes its refresh token once it ended,
//! whichever way it ended, and its sign-in file goes with its folder (RFC 0011, "Revocation";
//! NXS-457).

use std::io::{Read, Write};
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use clap::Subcommand;
use nexus_flow_facade::{
    DataDirError, Engine, Error, Options, RefusedChange, SessionEnded, SessionError,
    SessionPairingStarted, SessionStarted,
};
use serde::Serialize;

use crate::block_on::block_on;
use crate::cmd::pretty::{fields, short};
use crate::cmd::sync::session_engine;
use crate::cmd::{sign_in_device, sign_in_grant};
use crate::error::{CliError, Kind};
use crate::manufaktio::Host;
use crate::output::{Render, Style};

/// The variable that names the session `nxs session end` ends.
const NXS_SESSION: &str = "NXS_SESSION";

/// The verbs of `nxs session`.
#[derive(Debug, Subcommand)]
pub enum SessionCommand {
    /// Start a role session's member and print its invitation for pm to add; with --role pm
    /// --pairing, start pm's session and print its pairing request.
    Start {
        /// The session's role; only pm, with --pairing.
        #[arg(long, requires = "pairing")]
        role: Option<String>,
        /// Open pm's member for pairing into the developer's account.
        #[arg(long, requires = "role")]
        pairing: bool,
    },
    /// Complete the pairing of the pm session NXS_SESSION names with the device's response.
    CompletePairing {
        /// The response `nxs member pair` printed (`ncdb-pair-…`).
        response: String,
    },
    /// Ask the person's account to pair pm's session NXS_SESSION names, through the account's
    /// mailbox at manufakt.io's relay; prints JSON lines, waiting and then paired. Without
    /// [sync] account in nexus-flow.toml, it first prints the link of manufakt.io's page, where
    /// the person lets the session in. Ctrl-C (SIGINT) or SIGTERM while it waits withdraws the
    /// request. A request an earlier run left open, such as one killed with SIGKILL, lapses at
    /// the relay at most 10 minutes after it was posted; until then a new run fails at once, with
    /// no link, and says when.
    RequestPairing {
        /// How long to wait for a device of the account, in seconds; then the request is
        /// withdrawn. Without it, the request waits until it lapses.
        #[arg(long)]
        timeout: Option<u64>,
        /// manufakt.io's stage the session signs in to, one this build offers, as nxs sync
        /// --stage takes it; without it, the stage nexus-flow.toml names, else prod.
        #[arg(long, value_name = "stage")]
        stage: Option<String>,
    },
    /// Print the invitation of the session NXS_SESSION names again, as start or
    /// complete-pairing printed it.
    Invitation,
    /// End the session NXS_SESSION names: leave its spaces, wait until its relay confirmed its
    /// writes, and delete its database and keys.
    End {
        /// How long to wait for the relay, in seconds; without it, the wait has no bound.
        #[arg(long)]
        timeout: Option<u64>,
        /// End the session although its relay refused some of its writes, and drop those
        /// changes; every other change no relay confirmed still keeps it.
        #[arg(long)]
        discard_refused: bool,
        /// Confirm --discard-refused without being asked, as it needs with --json or without a
        /// terminal.
        #[arg(long, requires = "discard_refused")]
        yes: bool,
    },
}

/// Where `nxs session end --discard-refused` asks the person before it drops anything.
pub struct Ask<'a> {
    /// Whether a person reads the output in a terminal and can be asked.
    pub person: bool,
    /// Whether what the person types comes from a terminal, as `nxs member requests` needs to
    /// accept or decline (RFC 0011, "The person accepts").
    pub typed: bool,
    /// Whether stdout is a terminal, whatever format the output takes.
    pub screen: bool,
    /// Whether colour is on in that terminal.
    pub color: bool,
    /// Whether `stdin` is the process's own, which a thread may read while the command waits on
    /// something else, such as the browser (RFC 0012, "The flow, in order").
    pub process: bool,
    /// Where the person's answer comes from.
    pub stdin: &'a mut dyn Read,
    /// Where the question goes, before the command's output.
    pub out: &'a mut dyn Write,
}

/// What `nxs session` prints.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Printed {
    /// The session `start` started.
    Started {
        session: String,
        member: String,
        invitation: String,
        #[serde(skip)]
        verb: Verb,
    },
    /// The pm session `start --role pm --pairing` started.
    PairingStarted {
        session: String,
        member: String,
        pairing_request: String,
    },
    /// The session `end` ended, and with `--discard-refused` the refused changes it dropped.
    Ended {
        session: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        dropped: Option<Vec<Dropped>>,
        /// `false` when pm's session could not revoke the session grants under its own at the
        /// broker (RFC 0011; NXS-463); absent otherwise.
        #[serde(skip_serializing_if = "Option::is_none")]
        sessions_revoked: Option<bool>,
    },
}

/// A refused change `end --discard-refused` dropped.
#[derive(Debug, Serialize)]
pub struct Dropped {
    space: String,
    change: String,
    code: String,
}

impl From<RefusedChange> for Dropped {
    fn from(c: RefusedChange) -> Self {
        Dropped {
            space: c.space.to_string(),
            change: c.change,
            code: c.code,
        }
    }
}

/// The verb that printed a session's invitation.
#[derive(Debug, Clone, Copy)]
pub enum Verb {
    Start,
    CompletePairing,
    Invitation,
}

impl Printed {
    /// The session's invitation, as `verb` printed it.
    fn by(self, by: Verb) -> Self {
        match self {
            Printed::Started {
                session,
                member,
                invitation,
                ..
            } => Printed::Started {
                session,
                member,
                invitation,
                verb: by,
            },
            other => other,
        }
    }
}

/// Runs `nxs session` in `dir`.
pub fn run(
    dir: &Path,
    host: Arc<dyn Host>,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: SessionCommand,
    ask: Ask<'_>,
) -> Result<Printed, CliError> {
    match command {
        SessionCommand::Start {
            role: None,
            pairing: _,
        } => {
            let started = block_on(Engine::session_start_with(dir, options()?))?;
            Ok(started.into())
        }
        SessionCommand::Start {
            role: Some(role), ..
        } => {
            if role != "pm" {
                return Err(CliError {
                    kind: Kind::Validation,
                    msg: format!(
                        "only pm is paired into the developer's account: --role {role} --pairing starts no session; a role session starts with nxs session start alone"
                    ),
                });
            }
            let started = block_on(Engine::session_start_pairing_with(dir, options()?))?;
            Ok(started.into())
        }
        SessionCommand::CompletePairing { response } => {
            require_session("complete-pairing completes the pairing of")?;
            let engine = block_on(Engine::open(dir))?;
            let paired: Printed = block_on(engine.session_complete_pairing(&response))?.into();
            Ok(paired.by(Verb::CompletePairing))
        }
        // `nxs session request-pairing` writes lines as they come, so `dispatch` runs it with
        // `request_pairing::run` and never passes it here.
        SessionCommand::RequestPairing { .. } => unreachable!("dispatched on its own"),
        SessionCommand::Invitation => {
            require_session("invitation prints the invitation of")?;
            let engine = block_on(Engine::open(dir))?;
            let printed: Printed = block_on(engine.session_invitation())?.into();
            Ok(printed.by(Verb::Invitation))
        }
        SessionCommand::End {
            timeout,
            discard_refused: false,
            ..
        } => {
            require_session("end ends")?;
            let options = options().ok();
            let engine = session_engine(dir, &host, options.as_ref())?;
            // pm's token is read first: reading it may refresh, which replaces the refresh token
            // the revocation then names.
            let pm = options
                .as_ref()
                .and_then(|options| sign_in_grant::pm_token(host.as_ref(), options));
            let revocation = options
                .as_ref()
                .and_then(|options| sign_in_device::session_revocation(host.as_ref(), options));
            let timeout = timeout.map(Duration::from_secs);
            let ended: Printed = block_on(engine.session_end(timeout))?.into();
            let ended = revoke_sessions(ended, pm, host.as_ref());
            if let Some(revocation) = revocation {
                revocation.revoke();
            }
            Ok(ended)
        }
        SessionCommand::End {
            timeout,
            discard_refused: true,
            yes,
        } => {
            require_session("end ends")?;
            if !yes && !ask.person {
                return Err(CliError {
                    kind: Kind::Validation,
                    msg: "nxs session end --discard-refused drops the session's refused changes for good, so it asks first; with --json or without a terminal it cannot ask, and needs --yes as well".to_owned(),
                });
            }
            let options = options().ok();
            let pm = options
                .as_ref()
                .and_then(|options| sign_in_grant::pm_token(host.as_ref(), options));
            let revocation = options
                .as_ref()
                .and_then(|options| sign_in_device::session_revocation(host.as_ref(), options));
            let open = || session_engine(dir, &host, options.as_ref());
            let timeout = timeout.map(Duration::from_secs);
            let ended = if yes {
                end_dropping(&open, timeout)
            } else {
                end_asking(&open, timeout, ask)
            }?;
            let ended = revoke_sessions(ended, pm, host.as_ref());
            if let Some(revocation) = revocation {
                revocation.revoke();
            }
            Ok(ended)
        }
    }
}

/// Once pm's session ended, revokes every session grant under pm's with the token `pm` read
/// before (CEN-123, `all=true`); a revocation that fails is reported in `ended`, never fatal.
fn revoke_sessions(ended: Printed, pm: Option<sign_in_grant::PmToken>, host: &dyn Host) -> Printed {
    let Some(pm) = pm else {
        return ended;
    };
    match (ended, pm.revoke_all(host)) {
        (
            Printed::Ended {
                session, dropped, ..
            },
            false,
        ) => Printed::Ended {
            session,
            dropped,
            sessions_revoked: Some(false),
        },
        (ended, _) => ended,
    }
}

/// Ends the session, dropping the changes its relay refused, and prints them.
fn end_dropping(open: &Open<'_>, timeout: Option<Duration>) -> Result<Printed, CliError> {
    let engine = open()?;
    Ok(dropping(block_on(
        engine.session_end_dropping_refused(timeout),
    )?))
}

/// Ends the session, and when its relay refused some of its writes, shows them to the person and
/// drops them only once the person answers `yes`; any other answer keeps the session, refused.
fn end_asking(
    open: &Open<'_>,
    timeout: Option<Duration>,
    ask: Ask<'_>,
) -> Result<Printed, CliError> {
    let engine = open()?;
    let refused = match block_on(engine.session_end(timeout)) {
        Ok(ended) => return Ok(dropping(ended)),
        Err(e @ Error::SessionEnd(SessionError::Refused { .. })) => e,
        Err(e) => return Err(e.into()),
    };
    let Error::SessionEnd(SessionError::Refused { changes, .. }) = &refused else {
        unreachable!("matched as refused");
    };
    let question = format!(
        "{refused}\n\nDrop these {changes} refused change(s) for good and delete the session? Type yes to drop them: "
    );
    let asked = ask
        .out
        .write_all(crate::output::terminal_safe(&question).as_bytes())
        .and_then(|()| ask.out.flush());
    if asked.is_err() || answer(ask.stdin).trim() != "yes" {
        return Err(refused.into());
    }
    end_dropping(open, timeout)
}

/// Opens the session's engine, through its relay function when it is signed in to manufakt.io.
type Open<'a> = dyn Fn() -> Result<Engine, CliError> + 'a;

/// The first line `stdin` holds, without reading past it; empty when it holds none.
pub(crate) fn answer(stdin: &mut dyn Read) -> String {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    while let Ok(1) = stdin.read(&mut byte) {
        if byte[0] == b'\n' {
            break;
        }
        line.push(byte[0]);
    }
    String::from_utf8_lossy(&line).into_owned()
}

/// What `end --discard-refused` prints: the session, and the changes it dropped.
fn dropping(ended: SessionEnded) -> Printed {
    Printed::Ended {
        session: ended.session.to_string(),
        dropped: Some(ended.dropped.into_iter().map(Dropped::from).collect()),
        sessions_revoked: None,
    }
}

impl From<SessionStarted> for Printed {
    fn from(started: SessionStarted) -> Self {
        Printed::Started {
            session: started.session.to_string(),
            member: started.member,
            invitation: started.invitation,
            verb: Verb::Start,
        }
    }
}

/// Refuses a command that runs as the session `NXS_SESSION` names when it is unset, with a
/// message that says what `verb` does with that session.
fn require_session(verb: &str) -> Result<(), CliError> {
    let set = std::env::var_os(NXS_SESSION).is_some_and(|v| !v.is_empty());
    if !set {
        return Err(CliError {
            kind: Kind::Validation,
            msg: format!(
                "nxs session {verb} the session {NXS_SESSION} names, and {NXS_SESSION} is not set"
            ),
        });
    }
    Ok(())
}

impl From<SessionPairingStarted> for Printed {
    fn from(started: SessionPairingStarted) -> Self {
        Printed::PairingStarted {
            session: started.session.to_string(),
            member: started.member,
            pairing_request: started.pairing_request,
        }
    }
}

impl From<SessionEnded> for Printed {
    fn from(ended: SessionEnded) -> Self {
        Printed::Ended {
            session: ended.session.to_string(),
            dropped: None,
            sessions_revoked: None,
        }
    }
}

impl Render for Printed {
    fn markdown(&self) -> String {
        match self {
            Printed::Started {
                session,
                member,
                invitation,
                ..
            } => {
                format!(
                    "- session `{session}`\n- member `{member}`\n- invitation `{invitation}`\n\nHand the invitation to pm, and run nxs as this session with `NXS_SESSION={session}`.\n"
                )
            }
            Printed::PairingStarted {
                session,
                member,
                pairing_request,
            } => format!(
                "- session `{session}`\n- member `{member}`\n- pairing request `{pairing_request}`\n\nHand the pairing request to the developer, who answers it with `nxs member pair` on one of their devices; then run `NXS_SESSION={session} nxs session complete-pairing <response>`.\n",
            ),
            Printed::Ended {
                session,
                dropped,
                sessions_revoked,
            } => {
                let mut text =
                    format!("- session `{session}` ended: its database and keys are deleted\n");
                if *sessions_revoked == Some(false) {
                    text.push_str("- the role sessions' grants under pm's could not be revoked at the broker; they end with pm's grant\n");
                }
                for d in dropped.iter().flatten() {
                    text.push_str(&format!(
                        "- dropped refused change `{}` of space `{}` ({})\n",
                        d.change, d.space, d.code
                    ));
                }
                text
            }
        }
    }

    /// A `✓` line with the session's id in full, the invitation or request whole on a line of
    /// its own, and what to do with it.
    fn pretty(&self, style: &Style) -> String {
        match self {
            Printed::Started {
                session,
                member,
                invitation,
                verb,
            } => {
                let first = match verb {
                    Verb::Start => style.ok(&format!("✓ started session {session}")),
                    Verb::CompletePairing => style.ok(&format!("✓ paired session {session}")),
                    Verb::Invitation => format!("session {session}"),
                };
                let member = short(style, member);
                let hand = match verb {
                    Verb::CompletePairing => style.hint(
                        "hand the invitation to the developer, who adds pm with",
                        "nxs member add <invitation> --role pm",
                    ),
                    Verb::Start | Verb::Invitation => style.hint(
                        "hand the invitation to pm, who adds it with",
                        "nxs member add <invitation> --role <role>",
                    ),
                };
                format!(
                    "{first}\n\n{}\n{invitation}\n\n{hand}{}",
                    fields(style, &[("member", member)]),
                    style.hint(
                        "run nxs as this session with",
                        &format!("NXS_SESSION={session}")
                    )
                )
            }
            Printed::PairingStarted {
                session,
                pairing_request,
                ..
            } => format!(
                "{}\n\n{pairing_request}\n\n{}{}",
                style.ok(&format!(
                    "✓ started pm's session {session}, open for pairing"
                )),
                style.hint(
                    "hand the pairing request to the developer, who answers it on a device with",
                    "nxs member pair <request>"
                ),
                style.hint(
                    "then run",
                    &format!("NXS_SESSION={session} nxs session complete-pairing <response>")
                )
            ),
            Printed::Ended {
                session, dropped, ..
            } => {
                let mut text = format!(
                    "{}\n",
                    style.ok(&format!(
                        "✓ ended session {session}: its database and keys are deleted"
                    ))
                );
                for d in dropped.iter().flatten() {
                    text.push_str(&format!(
                        "  dropped refused change {} of space {} ({})\n",
                        d.change, d.space, d.code
                    ));
                }
                text
            }
        }
    }
}

pub mod request_pairing;

#[cfg(test)]
mod tests;
