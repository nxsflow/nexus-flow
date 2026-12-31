//! `nxs goal list [--status <status>]... [--all] [--coordination]` (RFC 0005, "Public surfaces
//! this RFC brings"; RFC 0013, "Goals"), through the seam's `Engine::goals`: the repository
//! space's goals, then the coordination space's, each with `space`; `--coordination` gives the
//! coordination's only. In each space the goals in focus come in their order, then the proposed
//! and later ones; `--all` adds the reached, dropped and moved ones, and `--status` gives the goals of
//! the statuses it names. Each goal prints the keys RFC 0005 lists, with `tickets` as a number.

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{
    DataDirError, Goal, GoalFilter, GoalScope, GoalStatus, NotAGoalStatus, Options,
};
use serde::Serialize;

use super::record::{MovedFrom, MovedTo};
use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::Render;

/// The arguments of `nxs goal list`.
#[derive(Debug, Args)]
pub struct ListArgs {
    /// Only the goals of this status; repeat it for several. Focus, proposed and later by
    /// default.
    #[arg(long, value_name = "status", value_parser = status)]
    status: Vec<GoalStatus>,
    /// Add the goals that are reached, dropped or moved.
    #[arg(long)]
    all: bool,
    /// Only the goals of the coordination space.
    #[arg(long)]
    coordination: bool,
}

fn status(text: &str) -> Result<GoalStatus, String> {
    text.parse().map_err(|e: NotAGoalStatus| e.to_string())
}

/// One goal of the list, with its keys in the order RFC 0005 lists them.
#[derive(Debug, Serialize)]
pub struct Row {
    id: String,
    key: String,
    title: String,
    space: &'static str,
    consumer: Option<String>,
    contributors: Vec<String>,
    moved_to: Option<MovedTo>,
    moved_from: Option<MovedFrom>,
    reached_when: Option<String>,
    target_date: Option<String>,
    status: &'static str,
    position: Option<u32>,
    status_at: Option<String>,
    status_comment: Option<String>,
    status_by: Option<String>,
    owner: Option<String>,
    created_at: Option<String>,
    created_by: Option<String>,
    conflict: Option<bool>,
    tickets: Option<u32>,
}

impl From<Goal> for Row {
    fn from(goal: Goal) -> Self {
        Row {
            id: goal.id,
            key: goal.key,
            title: goal.title,
            space: goal.space.as_str(),
            consumer: goal.consumer,
            contributors: goal.contributors,
            moved_to: goal.moved_to.map(MovedTo::from),
            moved_from: goal.moved_from.map(MovedFrom::from),
            reached_when: goal.reached_when,
            target_date: goal.target_date,
            status: goal.status.as_str(),
            position: goal.position,
            status_at: goal.status_at,
            status_comment: goal.status_comment,
            status_by: goal.status_by,
            owner: goal.owner,
            created_at: goal.created_at,
            created_by: goal.created_by,
            conflict: goal.conflict,
            tickets: goal.tickets,
        }
    }
}

/// The goals of a list, as a JSON array.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Listed(Vec<Row>);

impl Render for Listed {
    /// A table of the goals: space, position, key, title, status, since when, and the number
    /// of tickets, empty where it is not known.
    fn markdown(&self) -> String {
        let mut text = String::from(
            "| space | position | key | title | status | status since | tickets |\n\
             | --- | --- | --- | --- | --- | --- | --- |\n",
        );
        let shown = |n: Option<u32>| n.map(|n| n.to_string()).unwrap_or_default();
        for row in &self.0 {
            text.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} |\n",
                row.space,
                shown(row.position),
                row.key,
                row.title.replace('|', "\\|"),
                row.status,
                row.status_at.as_deref().unwrap_or_default(),
                shown(row.tickets),
            ));
        }
        text
    }
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ListArgs,
) -> Result<Listed, CliError> {
    let filter = GoalFilter {
        statuses: args.status,
        all: args.all,
        scope: if args.coordination {
            GoalScope::Coordination
        } else {
            GoalScope::Any
        },
    };
    let engine = crate::run_as::engine(dir, options)?;
    let goals = block_on(engine.goals(&filter))?;
    Ok(Listed(goals.into_iter().map(Row::from).collect()))
}
