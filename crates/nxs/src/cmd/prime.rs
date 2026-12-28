//! `nxs prime` (RFC 0003, "`nxs prime`"): what a session reads before it starts, and again after
//! its context is compacted. It has six parts, in this order: the usage, the role, the genesis,
//! the goals, the tickets and the decisions. The genesis and the goals share a paragraph below.
//!
//! **The usage**, through `Engine::usage`: one fixed text per module, compiled into the binary, under the
//! key `usage` in JSON and the heading "Using nxs" in Markdown. It is the same with or without a
//! role block, and before the first sync.
//!
//! **The role**, through `Engine::session_role`: run as a session, the session's `role`,
//! `role_file`, `ticket` and `ticket_key` from its role record, as keys before `decisions`
//! in JSON and under the heading "Role" in Markdown. The record is the only source. A device, a
//! session without a record and a record without a role get no role block, and the keys are
//! absent. With a role block, the role file's `prime` block in the working tree chooses the
//! genesis, goals and tickets parts and the topics of the decisions part; a missing role file or
//! an invalid block adds `role_file_error` after `ticket_key`, as the Markdown's last "Role"
//! line, and the output has none of those parts and every decision in force.
//!
//! **The genesis and the goals** ([`factory_text`]), when the block names them `full` or
//! `pointer`: `factory/GENESIS.md` and `factory/GOALS.md`, in full or as a pointer, under the
//! keys `genesis` and `goals` in JSON and the headings "Genesis" and "Goals in focus" in Markdown.
//!
//! **The tickets** ([`tickets`]), when the block names `tickets`: what `nxs ticket next --limit
//! <limit>` or `nxs ticket show <ticket_key>` prints, under the key `tickets` in JSON and the
//! heading "Next tickets" or "Your ticket" in Markdown.
//!
//! **The decisions**, through `Engine::rules_in_force`: the lines `nxs decision list --current`
//! prints, under the key `decisions` in JSON and the heading "Decisions in force" in Markdown.
//! With the block's `topics`, only those with one of them or with `all`: `decision_topics`
//! precedes `decisions` in JSON, and a line under the heading names the topics in Markdown.
//!
//! It reads the local copy only, does not sync, and writes no file.

use std::path::Path;

use nexus_flow_facade::{DataDirError, Engine, Options, SessionRole};
use serde::Serialize;

mod factory_text;
mod tickets;
mod topics;
mod usage;

use super::decision::list::index;
use super::decision::record::{Line, List};
use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::{Render, Style};

/// What `nxs prime` prints: `{ "usage": [ … ], "role": …, "role_file": …, "ticket": …,
/// "ticket_key": …, "role_file_error": …, "genesis": …, "goals": …, "tickets": …,
/// "decision_topics": [ … ], "decisions": [ … ] }` in JSON, the role keys only with a role block,
/// `role_file_error` only when the role file gave no block, `genesis`, `goals` and `tickets` only
/// when the block names them, `decision_topics` only with a topic filter; in Markdown the usage
/// under "Using nxs", the role block under "Role", the genesis under "Genesis", the goals under
/// "Goals in focus", the tickets under "Next tickets" or "Your ticket", then the index lines
/// under "Decisions in force".
#[derive(Debug, Serialize)]
pub struct Prime {
    usage: Vec<usage::Usage>,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    role: Option<Role>,
    /// `factory/GENESIS.md`, as the role file's `prime` block chooses; absent without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    genesis: Option<factory_text::FactoryText>,
    /// The goals in focus, as the role file's `prime` block chooses; absent without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    goals: Option<factory_text::FactoryText>,
    /// The tickets part the role file's `prime` block chooses; absent without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    tickets: Option<tickets::Tickets>,
    /// The topics the decisions part applied, sorted, unique, then `all`.
    #[serde(skip_serializing_if = "Option::is_none")]
    decision_topics: Option<Vec<String>>,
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
    /// Why the role file gave no `prime` block; absent when it gave one or none.
    #[serde(skip_serializing_if = "Option::is_none")]
    role_file_error: Option<FileError>,
}

/// `role_file_error`: `{code, message}`.
#[derive(Debug, Serialize)]
struct FileError {
    code: &'static str,
    message: String,
}

impl From<&SessionRole> for Role {
    fn from(role: &SessionRole) -> Self {
        Role {
            role: role.role.clone(),
            role_file: role.role_file.clone(),
            ticket: role.ticket.map(|t| t.to_string()),
            ticket_key: role.ticket_key.clone(),
            role_file_error: role.role_file_error.as_ref().map(|e| FileError {
                code: e.code.as_str(),
                message: e.message.clone(),
            }),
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
        if let Some(error) = &self.role_file_error {
            text.push_str(&format!("  error      {}\n", style.caution(&error.message)));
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
        if let Some(error) = &self.role_file_error {
            text.push_str(&format!("- role_file_error: {}\n", error.message));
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
        let texts: String = [&self.genesis, &self.goals]
            .into_iter()
            .flatten()
            .map(|part| format!("{}\n", part.markdown()))
            .collect();
        let tickets = match &self.tickets {
            Some(tickets) => format!("{}\n", tickets.markdown()),
            None => String::new(),
        };
        let usage = usage::markdown(&self.usage);
        let mut text = format!("{usage}{role}{texts}{tickets}# Decisions in force\n");
        if let Some(applied) = &self.decision_topics {
            text.push('\n');
            text.push_str(&topics::markdown(applied));
        }
        let lines = self.decisions.markdown();
        if !lines.is_empty() {
            text.push('\n');
            text.push_str(&lines);
        }
        text
    }

    /// The usage under "Using nxs", the role block under "Role", one labelled row per field, the
    /// genesis, goals and tickets parts under their headings, then the decisions in force as `nxs decision list
    /// --current` prints them for a person.
    fn pretty(&self, style: &Style) -> String {
        let role = match &self.role {
            Some(role) => format!("{}\n", role.pretty(style)),
            None => String::new(),
        };
        let texts: String = [&self.genesis, &self.goals]
            .into_iter()
            .flatten()
            .map(|part| format!("{}\n", part.pretty(style)))
            .collect();
        let tickets = match &self.tickets {
            Some(tickets) => format!("{}\n", tickets.pretty(style)),
            None => String::new(),
        };
        let usage = usage::pretty(&self.usage, style);
        let mut decisions = self.decisions.pretty(style);
        if let Some(applied) = &self.decision_topics {
            let heading = decisions.find('\n').map_or(decisions.len(), |at| at + 1);
            decisions.insert_str(heading, &topics::pretty(applied, style));
        }
        format!("{usage}{role}{texts}{tickets}{decisions}")
    }
}

/// The usage, then the session's role block, the genesis and goals from the working tree, the
/// tickets part and the decisions in force from the local copy, as the role file's `prime` block
/// chooses them.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Result<Prime, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let session = block_on(engine.session_role())?;
    let decision_topics = session
        .as_ref()
        .and_then(|s| s.prime.as_ref())
        .and_then(|prime| topics::applied(&prime.topics));
    let tickets = session
        .as_ref()
        .and_then(|s| Some((s, s.prime.as_ref()?.tickets?)))
        .map(|(role, chosen)| tickets::Tickets::read(&engine, chosen, role))
        .transpose()?;
    let prime = session.as_ref().and_then(|s| s.prime.as_ref());
    let genesis = prime
        .and_then(|p| p.genesis)
        .map(|mode| factory_text::FactoryText::genesis(dir, mode));
    let goals = prime
        .and_then(|p| p.goals)
        .map(|mode| factory_text::FactoryText::goals(dir, mode));
    let rules = block_on(engine.rules_in_force(decision_topics.as_deref().unwrap_or_default()))?;
    Ok(Prime {
        usage: Engine::usage().iter().map(usage::Usage::from).collect(),
        role: session.as_ref().map(Role::from),
        genesis,
        goals,
        tickets,
        decision_topics,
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
            genesis: None,
            goals: None,
            tickets: None,
            decision_topics: None,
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
            role_file_error: None,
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
    fn the_screen_shows_role_file_error_last_in_the_role_block() {
        let mut role = coder(None, None);
        role.role_file_error = Some(FileError {
            code: "role_file_missing",
            message: "the role file factory/roles/coder.md is missing from the working tree"
                .to_owned(),
        });
        let screen = prime(Some(role)).pretty(&plain());

        assert_eq!(
            after_usage(&screen),
            "Role\n\
             \x20 role       coder\n\
             \x20 role file  factory/roles/coder.md\n\
             \x20 error      the role file factory/roles/coder.md is missing from the working tree\n\
             \n\
             Decisions in force (0)\n"
        );
    }

    #[test]
    fn the_screen_names_the_applied_topics_under_the_decisions_heading() {
        let mut filtered = prime(Some(coder(None, None)));
        filtered.decision_topics = Some(vec!["review".to_owned(), "all".to_owned()]);
        let screen = filtered.pretty(&plain());

        assert!(
            screen.ends_with(
                "Decisions in force (0)\n\
                 Only the topics review and all; nxs decision list --current prints every decision in force.\n"
            ),
            "{screen}"
        );
    }

    #[test]
    fn the_screen_shows_the_tickets_part_between_the_role_block_and_the_decisions() {
        let mut primed = prime(Some(coder(None, None)));
        primed.tickets = Some(tickets::Tickets::Own {
            ticket: None,
            absent: tickets::Absent::NotNamed,
        });
        let screen = primed.pretty(&plain());

        assert_eq!(
            after_usage(&screen),
            "Role\n\
             \x20 role       coder\n\
             \x20 role file  factory/roles/coder.md\n\
             \n\
             Your ticket\n\
             The role record names no ticket.\n\
             \n\
             Decisions in force (0)\n"
        );
    }

    #[test]
    fn the_screen_shows_genesis_and_goals_between_the_role_block_and_the_tickets() {
        let mut primed = prime(Some(coder(None, None)));
        primed.genesis = Some(factory_text::FactoryText::genesis(
            Path::new("/nonexistent-nxs-prime"),
            nexus_flow_facade::PrimeMode::Pointer,
        ));
        primed.goals = Some(factory_text::FactoryText::goals(
            Path::new("/nonexistent-nxs-prime"),
            nexus_flow_facade::PrimeMode::Pointer,
        ));
        primed.tickets = Some(tickets::Tickets::Own {
            ticket: None,
            absent: tickets::Absent::NotNamed,
        });
        let screen = primed.pretty(&plain());

        assert_eq!(
            after_usage(&screen),
            "Role\n\
             \x20 role       coder\n\
             \x20 role file  factory/roles/coder.md\n\
             \n\
             Genesis\n\
             Read factory/GENESIS.md.\n\
             \n\
             Goals in focus\n\
             Read factory/GOALS.md.\n\
             \n\
             Your ticket\n\
             The role record names no ticket.\n\
             \n\
             Decisions in force (0)\n"
        );
    }

    #[test]
    fn without_a_role_block_the_screen_is_the_usage_then_the_decisions() {
        let screen = prime(None).pretty(&plain());

        assert_eq!(after_usage(&screen), "Decisions in force (0)\n");
    }
}
