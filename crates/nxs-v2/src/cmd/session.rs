//! `nxs session start` and `nxs session end` (RFC 0001, "Starting a role session", "Ending a
//! session's member", "Public surfaces this RFC brings"), through the seam's
//! `Engine::session_start` and `Engine::session_end`.
//!
//! `start` prints `session`, `member` and `invitation`: the session's id, which `NXS_SESSION`
//! names to run as it, its member's id, `null` until NoCentralDB can say it before pm adds the
//! member (RFC 0001, R16; decided by the owner, NEX-259; a stop-gap NEX-262 removes), and the
//! invitation pm adds with `nxs member add`. It holds nothing secret.
//!
//! `end` ends the session `NXS_SESSION` names and prints `session`. It runs as that session, so
//! it opens the session's database from the environment, as `Engine::open` does, and never the
//! device's: a session's machine need not have one. Without `NXS_SESSION` it refuses.

use std::path::Path;

use clap::Subcommand;
use nexus_flow_seam::{DataDirError, Engine, Options, SessionEnded, SessionStarted};
use serde::Serialize;

use crate::block_on::block_on;
use crate::error::{CliError, Kind};
use crate::output::Render;

/// The variable that names the session `nxs session end` ends.
const NXS_SESSION: &str = "NXS_SESSION";

/// The verbs of `nxs session`.
#[derive(Debug, Subcommand)]
pub enum SessionCommand {
    /// Start a role session's member and print its invitation for pm to add.
    Start,
    /// End the session NXS_SESSION names, and delete its database and keys.
    End,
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
    },
    /// The session `end` ended.
    Ended { session: String },
}

/// Runs `nxs session` in `dir`.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: SessionCommand,
) -> Result<Printed, CliError> {
    match command {
        SessionCommand::Start => {
            let started = block_on(Engine::session_start_with(dir, options()?))?;
            Ok(started.into())
        }
        SessionCommand::End => {
            let set = std::env::var_os(NXS_SESSION).is_some_and(|v| !v.is_empty());
            if !set {
                return Err(CliError {
                    kind: Kind::Validation,
                    msg: format!(
                        "nxs session end ends the session {NXS_SESSION} names, and {NXS_SESSION} is not set"
                    ),
                });
            }
            let engine = block_on(Engine::open(dir))?;
            Ok(block_on(engine.session_end())?.into())
        }
    }
}

impl From<SessionStarted> for Printed {
    fn from(started: SessionStarted) -> Self {
        Printed::Started {
            session: started.session.to_string(),
            member: started.member,
            invitation: started.invitation,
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
            } => {
                let member = match member {
                    Some(member) => format!("member `{member}`"),
                    None => "member: known once pm has added it".to_owned(),
                };
                format!(
                    "- session `{session}`\n- {member}\n- invitation `{invitation}`\n\nHand the invitation to pm, and run nxs as this session with `NXS_SESSION={session}`.\n"
                )
            }
            Printed::Ended { session } => {
                format!("- session `{session}` ended: its database and keys are deleted\n")
            }
        }
    }
}
