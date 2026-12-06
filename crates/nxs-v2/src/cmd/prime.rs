//! `nxs prime` (RFC 0003, "`nxs prime`"): what a session reads before it starts, and again after
//! its context is compacted. It has three parts, in this order.
//!
//! **The usage**, through `Engine::usage`: one fixed text per module, compiled into the binary, under the
//! key `usage` in JSON and the heading "Using nxs" in Markdown. It is the same with or without a
//! role block, and before the first sync.
//!
//! **The role**, through `Engine::session_role`: run as a session, the session's `role`,
//! `role_file`, `ticket` and `ticket_key` from its role record, as keys before `decisions`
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

use nexus_flow_seam::{DataDirError, Engine, Options, SessionRole};
use serde::Serialize;

mod usage;

use super::decision::list::index;
use super::decision::record::{Line, List};
use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::{Render, Style};

/// What `nxs prime` prints: `{ "usage": [ … ], "role": …, "role_file": …, "ticket": …,
/// "ticket_key": …, "decisions": [ … ] }` in JSON, the role keys only with a role block, and in
/// Markdown the usage under "Using nxs", the role block under "Role", then the index lines under
/// "Decisions in force".
#[derive(Debug, Serialize)]
pub struct Prime {
    usage: Vec<usage::Usage>,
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

    /// The role block for a person: the ticket's key in cyan, or its ref, and no ticket row when
    /// the record names no ticket.
    fn pretty(&self, style: &Style) -> String {
        let mut text = format!(
            "Role\n  role       {}\n  role file  {}\n",
            self.role, self.role_file
        );
        if let Some(ticket) = self.shown_ticket() {
            text.push_str(&format!("  ticket     {}\n", style.ticket(ticket)));
        }
        text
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
        let usage = usage::markdown(&self.usage);
        let lines = self.decisions.markdown();
        if lines.is_empty() {
            return format!("{usage}{role}# Decisions in force\n");
        }
        format!("{usage}{role}# Decisions in force\n\n{lines}")
    }

    /// The usage under "Using nxs", the role block under "Role", one labelled row per field, then
    /// the decisions in force as `nxs decision list --current` prints them for a person.
    fn pretty(&self, style: &Style) -> String {
        let role = match &self.role {
            Some(role) => format!("{}\n", role.pretty(style)),
            None => String::new(),
        };
        let usage = usage::pretty(&self.usage, style);
        format!("{usage}{role}{}", self.decisions.pretty(style))
    }
}

/// The usage, then the session's role block and the decisions in force from the local copy.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Result<Prime, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let role = block_on(engine.session_role())?.map(Role::from);
    let rules = block_on(engine.rules_in_force(&[]))?;
    Ok(Prime {
        usage: Engine::usage().iter().map(usage::Usage::from).collect(),
        role,
        decisions: index(&engine, rules)?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain() -> Style {
        Style {
            color: false,
            width: 80,
            verbose: false,
            now: 0,
        }
    }

    /// A prime with no module in its usage part, so the screen shows the role block and the
    /// decisions after the heading "Using nxs"; `tests/prime_usage.rs` holds the texts.
    fn prime(role: Option<Role>) -> Prime {
        Prime {
            usage: Vec::new(),
            role,
            decisions: List {
                decisions: Vec::new(),
            },
        }
    }

    /// The screen after its usage part, which has no module here.
    fn after_usage(screen: &str) -> &str {
        screen
            .strip_prefix("Using nxs\n\n")
            .unwrap_or_else(|| panic!("the usage part first: {screen}"))
    }

    fn coder(ticket: Option<&str>, ticket_key: Option<&str>) -> Role {
        Role {
            role: "coder".to_owned(),
            role_file: "factory/roles/coder.md".to_owned(),
            ticket: ticket.map(str::to_owned),
            ticket_key: ticket_key.map(str::to_owned),
        }
    }

    #[test]
    fn the_screen_shows_the_role_block_first_then_the_decisions() {
        let screen = prime(Some(coder(Some("5d0e/a03e"), Some("NXS-336")))).pretty(&plain());

        assert_eq!(
            after_usage(&screen),
            "Role\n\
             \x20 role       coder\n\
             \x20 role file  factory/roles/coder.md\n\
             \x20 ticket     NXS-336\n\
             \n\
             Decisions in force (0)\n"
        );
    }

    #[test]
    fn the_screens_ticket_falls_back_to_the_ref_and_is_left_out_without_one() {
        let by_ref = prime(Some(coder(Some("5d0e/a03e"), None))).pretty(&plain());
        let none = prime(Some(coder(None, None))).pretty(&plain());
        let none = after_usage(&none);

        assert!(by_ref.contains("  ticket     5d0e/a03e\n"), "{by_ref}");
        assert!(!none.contains("ticket"), "{none}");
        assert!(
            none.ends_with("factory/roles/coder.md\n\nDecisions in force (0)\n"),
            "{none}"
        );
    }

    #[test]
    fn without_a_role_block_the_screen_is_the_usage_then_the_decisions() {
        let screen = prime(None).pretty(&plain());

        assert_eq!(after_usage(&screen), "Decisions in force (0)\n");
    }
}
