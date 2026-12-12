//! `nxs session start [--role pm --pairing]`, `nxs session complete-pairing <response>`, `nxs
//! session invitation` and `nxs session end` (RFC 0001, "Starting pm", "Starting a role session",
//! "Ending a session's member", "Public surfaces this RFC brings"), through the seam's
//! `Engine::session_start`, `session_start_pairing`, `session_complete_pairing`,
//! `session_invitation` and `session_end`.
//!
//! `start` prints `session`, `member` and `invitation`: the session's id, which `NXS_SESSION`
//! names to run as it, its member's id, `null` until NoCentralDB can say it before pm adds the
//! member (RFC 0001, R16; decided by the owner, NEX-259; a stop-gap NEX-262 removes), and the
//! invitation pm adds with `nxs member add`. It holds nothing secret. With `--role pm --pairing`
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
//! refused with `conflict`, and the database and keys are kept (NXS-310). A session signed in to
//! manufakt.io with a device code revokes its refresh token once it ended, and its sign-in file
//! goes with its folder (RFC 0011, "Revocation"; NXS-457).

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use clap::Subcommand;
use nexus_flow_facade::{
    DataDirError, Engine, Options, SessionEnded, SessionPairingStarted, SessionStarted,
};
use serde::Serialize;

use crate::block_on::block_on;
use crate::cmd::pretty::{fields, short};
use crate::cmd::sign_in_device;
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
    /// Print the invitation of the session NXS_SESSION names again, as start or
    /// complete-pairing printed it.
    Invitation,
    /// End the session NXS_SESSION names: leave its spaces, wait until its relay confirmed its
    /// writes, and delete its database and keys.
    End {
        /// How long to wait for the relay, in seconds; without it, the wait has no bound.
        #[arg(long)]
        timeout: Option<u64>,
    },
}

/// What `nxs session` prints.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Printed {
    /// The session `start` started.
    Started {
        session: String,
        member: Option<String>,
        invitation: String,
        #[serde(skip)]
        verb: Verb,
    },
    /// The pm session `start --role pm --pairing` started.
    PairingStarted {
        session: String,
        member: Option<String>,
        pairing_request: String,
    },
    /// The session `end` ended.
    Ended { session: String },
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
        SessionCommand::Invitation => {
            require_session("invitation prints the invitation of")?;
            let engine = block_on(Engine::open(dir))?;
            let printed: Printed = block_on(engine.session_invitation())?.into();
            Ok(printed.by(Verb::Invitation))
        }
        SessionCommand::End { timeout } => {
            require_session("end ends")?;
            let engine = block_on(Engine::open(dir))?;
            let revocation = options()
                .ok()
                .and_then(|options| sign_in_device::session_revocation(host.as_ref(), &options));
            let timeout = timeout.map(Duration::from_secs);
            let ended: Printed = block_on(engine.session_end(timeout))?.into();
            if let Some(revocation) = revocation {
                revocation.revoke();
            }
            Ok(ended)
        }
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
                let member = match member {
                    Some(member) => format!("member `{member}`"),
                    None => "member: known once pm has added it".to_owned(),
                };
                format!(
                    "- session `{session}`\n- {member}\n- invitation `{invitation}`\n\nHand the invitation to pm, and run nxs as this session with `NXS_SESSION={session}`.\n"
                )
            }
            Printed::PairingStarted {
                session,
                pairing_request,
                ..
            } => format!(
                "- session `{session}`\n- member: known once the developer has added it\n- pairing request `{pairing_request}`\n\nHand the pairing request to the developer, who answers it with `nxs member pair` on one of their devices; then run `NXS_SESSION={session} nxs session complete-pairing <response>`.\n"
            ),
            Printed::Ended { session } => {
                format!("- session `{session}` ended: its database and keys are deleted\n")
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
                let member = match member {
                    Some(member) => short(style, member),
                    None => style.dim("known once pm has added it"),
                };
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
            Printed::Ended { session } => format!(
                "{}\n",
                style.ok(&format!(
                    "✓ ended session {session}: its database and keys are deleted"
                ))
            ),
        }
    }
}

#[cfg(test)]
mod tests;
