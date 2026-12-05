//! `nxs prime` (RFC 0003, "`nxs prime`"): what a session reads before it starts, and again after
//! its context is compacted. It has two parts.
//!
//! **The role**, through `Engine::session_role`: run as a session, the session's `role`,
//! `role_file`, `ticket` and `ticket_key` from its signed role record, as keys before `decisions`
//! in JSON and under the heading "Role" in Markdown. The record is the only source. A device, a
//! session without a record and a record without a role get no role block, and the keys are
//! absent.
//!
//! **The decisions**, through `Engine::rules_in_force`: the lines `nxs decision list --current`
//! prints, under the key `decisions` in JSON and the heading "Decisions in force" in Markdown,
//! unchanged by the role block.
//!
//! It reads the local copy only, does not sync, and writes no file.

use std::path::Path;

use nexus_flow_seam::{DataDirError, Options, SessionRole};
use serde::Serialize;

use super::decision::list::index;
use super::decision::record::{Line, List};
use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::{Render, Style};

/// What `nxs prime` prints: `{ "role": …, "role_file": …, "ticket": …, "ticket_key": …,
/// "decisions": [ … ] }` in JSON, the role keys only with a role block, and in Markdown the role
/// block under "Role", then the index lines under "Decisions in force".
#[derive(Debug, Serialize)]
pub struct Prime {
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    role: Option<Role>,
    #[serde(flatten)]
    decisions: List<Line>,
}

/// The role block: all four keys, `ticket` and `ticket_key` `null` when they have no value.
#[derive(Debug, Serialize)]
struct Role {
    role: String,
    role_file: String,
    /// The record's ticket as `<space id>/<object id>`, as `nxs member list` prints it.
    ticket: Option<String>,
    ticket_key: Option<String>,
}

impl From<SessionRole> for Role {
    fn from(role: SessionRole) -> Self {
        Role {
            role: role.role,
            role_file: role.role_file,
            ticket: role.ticket.map(|t| t.to_string()),
            ticket_key: role.ticket_key,
        }
    }
}

impl Role {
    /// The ticket as the Markdown and the screen show it: the key, else the ref.
    fn shown_ticket(&self) -> Option<&str> {
        self.ticket_key.as_deref().or(self.ticket.as_deref())
    }

    fn markdown(&self) -> String {
        let mut text = format!(
            "# Role\n\n- role: {}\n- role_file: {}\n",
            self.role, self.role_file
        );
        if let Some(ticket) = self.shown_ticket() {
            text.push_str(&format!("- ticket: {ticket}\n"));
        }
        text
    }
}

impl Render for Prime {
    fn markdown(&self) -> String {
        let role = match &self.role {
            Some(role) => format!("{}\n", role.markdown()),
            None => String::new(),
        };
        let lines = self.decisions.markdown();
        if lines.is_empty() {
            return format!("{role}# Decisions in force\n");
        }
        format!("{role}# Decisions in force\n\n{lines}")
    }

    /// The decisions in force as `nxs decision list --current` prints them for a person.
    fn pretty(&self, style: &Style) -> String {
        self.decisions.pretty(style)
    }
}

/// Reads the session's role block and the decisions in force from the local copy.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Result<Prime, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let role = block_on(engine.session_role())?.map(Role::from);
    let rules = block_on(engine.rules_in_force())?;
    Ok(Prime {
        role,
        decisions: index(&engine, rules)?,
    })
}
