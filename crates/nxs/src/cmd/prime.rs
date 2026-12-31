//! `nxs prime` (RFC 0003, "`nxs prime`"; RFC 0013, "`nxs prime`"): what a session reads before it
//! starts, and again after its context is compacted. Its parts, always in this order: the usage,
//! the role, FACTORY, CONFIG, GENESIS, the goals, the tickets and the decisions.
//!
//! **The usage**, through `Engine::usage`: one fixed text per module, compiled into the binary, under the
//! key `usage` in JSON and the heading "Using nxs" in Markdown. It is the same with or without a
//! role block, and before the first sync.
//!
//! **Where the rules come from.** A member that holds the repository's factory space, such as pm,
//! reads the role, FACTORY, CONFIG and GENESIS there once it holds a FACTORY, and the goals from
//! the goal records. Every other member, and every member of a repository whose factory space
//! holds no FACTORY yet, reads the files of the working tree's `factory/` folder; a role session
//! does so until it has copies to read. Each part names its `source`.
//!
//! **The role**, through `Engine::session_role`: run as a session, the session's `role`, the
//! role's `role_source`, `role_version`, `ticket`, `ticket_key` and `role_text`, its body, as keys
//! before the text parts in JSON and under the heading "Role" in Markdown, the body after the
//! list. The record is the only source of the role and the ticket. A device, a session without a
//! record and a record without a role get no role block, and the keys are absent. The role's
//! `prime` block chooses the text parts, the tickets part and the topics of the decisions part; a
//! role without one gets the defaults: FACTORY, CONFIG and GENESIS in full, the goals as an
//! outline. A missing role or an invalid block adds `role_error` and the defaults.
//!
//! **FACTORY, CONFIG, GENESIS and the goals** ([`factory_text`]), as the block chooses them, in
//! full, as an outline or as a pointer. A device, which has no role, gets the goals only, as an
//! outline.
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
//! **The budget** ([`budget`]): 64 KiB of Markdown, or the block's `budget` in KiB. Over it, the
//! decisions are cut, then the goals, GENESIS and the tickets are lowered, never the usage, the
//! role, FACTORY or CONFIG; `decisions_cut` precedes `decisions` when some are left out, `budget`
//! comes last in JSON, and "# Budget" last in Markdown lists every step taken.
//!
//! It reads the local copy only, does not sync, and writes no file.

use std::path::Path;

use nexus_flow_facade::{
    DataDirError, Engine, Error, GoalError, GoalFilter, Options, PrimeBlock, PrimeMode, RuleSource,
    SessionRole, DEFAULT_BUDGET,
};
use serde::Serialize;

mod budget;
mod factory_text;
mod tickets;
mod topics;
mod usage;

use super::decision::list::index;
use super::decision::record::{Line, List};
use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::{Render, Style};

/// What `nxs prime` prints: `{ "usage": [ … ], "role": …, "role_source": …, "role_version": …,
/// "ticket": …, "ticket_key": …, "role_error": …, "role_text": …, "factory": …, "config": …,
/// "genesis": …, "goals": …, "tickets": …, "decision_topics": [ … ], "decisions": [ … ] }` in
/// JSON, the role keys only with a role block, `role_error` only when the role gave no block, a
/// text part only when the block or the defaults name it, `tickets` only when the block names
/// it, `decision_topics` only with a topic filter; in Markdown each under its heading, in this
/// order.
#[derive(Debug, Serialize)]
pub struct Prime {
    usage: Vec<usage::Usage>,
    #[serde(flatten, skip_serializing_if = "Option::is_none")]
    role: Option<Role>,
    /// FACTORY; absent for a device and with `factory: none`.
    #[serde(skip_serializing_if = "Option::is_none")]
    factory: Option<factory_text::FactoryText>,
    /// CONFIG; absent for a device and with `config: none`.
    #[serde(skip_serializing_if = "Option::is_none")]
    config: Option<factory_text::FactoryText>,
    /// GENESIS; absent for a device and with `genesis: none`.
    #[serde(skip_serializing_if = "Option::is_none")]
    genesis: Option<factory_text::FactoryText>,
    /// The goals; absent with `goals: none`.
    #[serde(skip_serializing_if = "Option::is_none")]
    goals: Option<factory_text::FactoryText>,
    /// The tickets part the role's `prime` block chooses; absent without one.
    #[serde(skip_serializing_if = "Option::is_none")]
    tickets: Option<tickets::Tickets>,
    /// The topics the decisions part applied, sorted, unique, then `all`.
    #[serde(skip_serializing_if = "Option::is_none")]
    decision_topics: Option<Vec<String>>,
    /// The decisions the budget left out; absent when it left none out.
    #[serde(skip_serializing_if = "Option::is_none")]
    decisions_cut: Option<budget::DecisionsCut>,
    #[serde(flatten)]
    decisions: List<Line>,
    /// The budget, and every step taken to fit into it.
    budget: budget::Budget,
}

/// The role block: `ticket` and `ticket_key` `null` when they have no value, `role_version` and
/// `role_text` `null` when the role is missing.
#[derive(Debug, Serialize)]
struct Role {
    role: String,
    /// `factory_space` or `files`.
    role_source: &'static str,
    role_version: Option<String>,
    /// The record's ticket as `<space id>/<object id>`, as `nxs member list` prints it.
    ticket: Option<String>,
    ticket_key: Option<String>,
    /// Why the role gave no `prime` block; absent when it gave one or none.
    #[serde(skip_serializing_if = "Option::is_none")]
    role_error: Option<RoleError>,
    /// The role's body, without its `prime` block.
    role_text: Option<String>,
}

/// `role_error`: `{code, message}`.
#[derive(Debug, Serialize)]
struct RoleError {
    code: &'static str,
    message: String,
}

impl From<&SessionRole> for Role {
    fn from(role: &SessionRole) -> Self {
        Role {
            role: role.role.clone(),
            role_source: role.role_source.as_str(),
            role_version: role.role_version.clone(),
            ticket: role.ticket.map(|t| t.to_string()),
            ticket_key: role.ticket_key.clone(),
            role_error: role.role_error.as_ref().map(|e| RoleError {
                code: e.code.as_str(),
                message: e.message.clone(),
            }),
            role_text: role.role_text.clone(),
        }
    }
}

impl Role {
    /// The ticket as the Markdown and the screen show it: the key, else the ref.
    fn shown_ticket(&self) -> Option<&str> {
        self.ticket_key.as_deref().or(self.ticket.as_deref())
    }

    /// The role's body after a blank line, or nothing without one.
    fn body(&self) -> String {
        match &self.role_text {
            Some(text) if !text.is_empty() => {
                let end = if text.ends_with('\n') { "" } else { "\n" };
                format!("\n{text}{end}")
            }
            _ => String::new(),
        }
    }

    /// The role block for a person: the ticket's key in cyan, or its ref, and no ticket row when
    /// the record names no ticket, then the role's body.
    fn pretty(&self, style: &Style) -> String {
        let mut text = format!(
            "Role\n  role       {}\n  source     {}\n",
            self.role, self.role_source
        );
        if let Some(ticket) = self.shown_ticket() {
            text.push_str(&format!("  ticket     {}\n", style.ticket(ticket)));
        }
        if let Some(error) = &self.role_error {
            text.push_str(&format!("  error      {}\n", style.caution(&error.message)));
        }
        text.push_str(&self.body());
        text
    }

    fn markdown(&self) -> String {
        let mut text = format!(
            "# Role\n\n- role: {}\n- role_source: {}\n",
            self.role, self.role_source
        );
        if let Some(ticket) = self.shown_ticket() {
            text.push_str(&format!("- ticket: {ticket}\n"));
        }
        if let Some(error) = &self.role_error {
            text.push_str(&format!("- role_error: {}\n", error.message));
        }
        text.push_str(&self.body());
        text
    }
}

impl Prime {
    /// FACTORY, CONFIG, GENESIS and the goals, those it has, in this order.
    fn texts(&self) -> impl Iterator<Item = &factory_text::FactoryText> {
        [&self.factory, &self.config, &self.genesis, &self.goals]
            .into_iter()
            .flatten()
    }
}

impl Render for Prime {
    fn markdown(&self) -> String {
        let role = match &self.role {
            Some(role) => format!("{}\n", role.markdown()),
            None => String::new(),
        };
        let texts: String = self
            .texts()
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
        if let Some(cut) = &self.decisions_cut {
            text.push('\n');
            text.push_str(&cut.line());
        }
        let lines = self.decisions.markdown();
        if !lines.is_empty() {
            text.push('\n');
            text.push_str(&lines);
        }
        let budget = self.budget.markdown();
        if !budget.is_empty() {
            text.push('\n');
            text.push_str(&budget);
        }
        text
    }

    /// The usage under "Using nxs", the role block under "Role", one labelled row per field, the
    /// text parts and the tickets part under their headings, then the decisions in force as `nxs decision list
    /// --current` prints them for a person.
    fn pretty(&self, style: &Style) -> String {
        let role = match &self.role {
            Some(role) => format!("{}\n", role.pretty(style)),
            None => String::new(),
        };
        let texts: String = self
            .texts()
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
        if let Some(cut) = &self.decisions_cut {
            let heading = decisions.find('\n').map_or(decisions.len(), |at| at + 1);
            let line = format!(
                "{}\n",
                style.dim(cut.line().trim_end().replace('`', "").as_str())
            );
            decisions.insert_str(heading, &line);
        }
        let budget = match self.budget.pretty(style) {
            budget if budget.is_empty() => budget,
            budget => format!("\n{budget}"),
        };
        format!("{usage}{role}{texts}{tickets}{decisions}{budget}")
    }
}

/// The usage, then the session's role block, FACTORY, CONFIG, GENESIS and the goals from where
/// this member reads them, the tickets part and the decisions in force from the local copy, as
/// the role's `prime` block chooses them.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Result<Prime, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let session = block_on(engine.session_role())?;
    let block: Option<PrimeBlock> = session
        .as_ref()
        .map(|s| s.prime.clone().unwrap_or_default());
    let decision_topics = block
        .as_ref()
        .and_then(|prime| topics::applied(&prime.topics));
    let tickets = session
        .as_ref()
        .and_then(|s| Some((s, block.as_ref()?.tickets?)))
        .map(|(role, chosen)| tickets::Tickets::read(&engine, chosen, role))
        .transpose()?;
    let rules = block_on(engine.prime_rules())?;
    let text = |heading, target, rule, mode: Option<PrimeMode>| {
        mode.map(|mode| factory_text::FactoryText::rule(heading, target, rule, mode))
    };
    let (factory, config, genesis) = match &block {
        Some(block) => (
            text("Factory", "factory", &rules.factory, block.factory),
            text("Config", "config", &rules.config, block.config),
            text("Genesis", "genesis", &rules.genesis, block.genesis),
        ),
        None => (None, None, None),
    };
    let goals_mode = match &block {
        Some(block) => block.goals,
        None => PrimeBlock::default().goals,
    };
    let goals = match goals_mode {
        None => None,
        Some(mode) if rules.source == RuleSource::Files => {
            Some(factory_text::FactoryText::goals_file(dir, mode))
        }
        Some(mode) => {
            let goals = match block_on(engine.goals(&GoalFilter::default())) {
                Ok(goals) => goals,
                Err(Error::Goal(GoalError::NoCoordinationSpace)) => Vec::new(),
                Err(e) => return Err(e.into()),
            };
            Some(factory_text::FactoryText::goals_space(&goals, mode))
        }
    };
    let rules = block_on(engine.rules_in_force(decision_topics.as_deref().unwrap_or_default()))?;
    let kib = block
        .as_ref()
        .and_then(|b| b.budget)
        .unwrap_or(DEFAULT_BUDGET);
    let mut prime = Prime {
        usage: Engine::usage().iter().map(usage::Usage::from).collect(),
        role: session.as_ref().map(Role::from),
        factory,
        config,
        genesis,
        goals,
        tickets,
        decisions_cut: None,
        decisions: index(&engine, rules)?,
        budget: budget::Budget::new(kib),
        decision_topics,
    };
    let topics = prime.decision_topics.is_some();
    budget::fit(&mut prime, &engine, session.as_ref(), topics)?;
    Ok(prime)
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
            factory: None,
            config: None,
            genesis: None,
            goals: None,
            tickets: None,
            decision_topics: None,
            decisions_cut: None,
            decisions: List {
                decisions: Vec::new(),
            },
            budget: budget::Budget::new(DEFAULT_BUDGET),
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
            role_source: "files",
            role_version: None,
            ticket: ticket.map(str::to_owned),
            ticket_key: ticket_key.map(str::to_owned),
            role_error: None,
            role_text: None,
        }
    }

    #[test]
    fn the_screen_shows_the_role_block_first_then_the_decisions() {
        let screen = prime(Some(coder(Some("5d0e/a03e"), Some("NXS-336")))).pretty(&plain());

        assert_eq!(
            after_usage(&screen),
            "Role\n\
             \x20 role       coder\n\
             \x20 source     files\n\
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
            none.ends_with("source     files\n\nDecisions in force (0)\n"),
            "{none}"
        );
    }

    #[test]
    fn the_screen_shows_role_error_last_in_the_role_block() {
        let mut role = coder(None, None);
        role.role_error = Some(RoleError {
            code: "role_missing",
            message: "the role file factory/roles/coder.md is missing from the working tree"
                .to_owned(),
        });
        let screen = prime(Some(role)).pretty(&plain());

        assert_eq!(
            after_usage(&screen),
            "Role\n\
             \x20 role       coder\n\
             \x20 source     files\n\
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
             \x20 source     files\n\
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
        let rule = nexus_flow_facade::Rule {
            source: RuleSource::Files,
            path: Some("factory/GENESIS.md"),
            markdown: None,
            version: None,
        };
        primed.genesis = Some(factory_text::FactoryText::rule(
            "Genesis",
            "genesis",
            &rule,
            PrimeMode::Pointer,
        ));
        primed.goals = Some(factory_text::FactoryText::goals_file(
            Path::new("/nonexistent-nxs-prime"),
            PrimeMode::Pointer,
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
             \x20 source     files\n\
             \n\
             Genesis\n\
             Read factory/GENESIS.md.\n\
             \n\
             Goals\n\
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
