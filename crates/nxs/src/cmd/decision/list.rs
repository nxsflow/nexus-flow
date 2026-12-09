//! `nxs decision list` (RFC 0003, "Reading decisions"), through `Engine::decisions`, or
//! `Engine::decisions_full` with `--full`: the index of the decisions the filters select, oldest
//! first, or the same decisions in full. A Markdown index line ends with the decision's handle, or
//! with its object id where the local copy holds another decision of that handle, through
//! `Engine::decisions_with_handle`, so every line names a key `nxs decision show` accepts. An empty
//! list prints `{"decisions":[]}` in JSON and one line in Markdown, so an empty answer is never
//! empty output: that no decision is recorded, or with a filter that none matches.

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{DataDirError, DecisionFilter, DecisionIndexLine, Engine, Options};
use serde::Serialize;

use super::record::{Full, Gap, Line, List};
use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::{Render, Style};

/// The arguments of `nxs decision list`; the filters combine.
#[derive(Debug, Args)]
pub struct ListArgs {
    /// Print every selected decision in full instead of its index line.
    #[arg(long)]
    full: bool,
    /// Leave out the decisions another decision supersedes.
    #[arg(long)]
    current: bool,
    /// Only the decisions about this ticket, goal or request, such as NEX-22.
    #[arg(long, value_name = "label")]
    ticket: Option<String>,
    /// Only the decisions with this topic.
    #[arg(long, value_name = "tag")]
    topic: Option<String>,
    /// Only the decisions made on or after this day.
    #[arg(long, value_name = "YYYY-MM-DD")]
    since: Option<String>,
}

/// What `nxs decision list` reads: index lines, or decisions in full.
pub enum Listed {
    Index(Selected<Line>),
    Full(Selected<Full>),
}

/// The decisions the filters selected, and whether any filter was given: the list as
/// [`List`] prints it, and in Markdown a line of its own when it is empty.
#[derive(Debug, Serialize)]
pub struct Selected<T> {
    #[serde(flatten)]
    list: List<T>,
    #[serde(skip)]
    filtered: bool,
}

impl<T: Render + Gap + Serialize> Render for Selected<T> {
    fn markdown(&self) -> String {
        match (self.list.decisions.is_empty(), self.filtered) {
            (false, _) => self.list.markdown(),
            (true, false) => "No decisions are recorded.\n".to_owned(),
            (true, true) => "No decision matches the filters.\n".to_owned(),
        }
    }

    /// The list for a person, or the line Markdown prints when it is empty.
    fn pretty(&self, style: &Style) -> String {
        if self.list.decisions.is_empty() {
            return self.markdown();
        }
        self.list.pretty(style)
    }
}

/// Reads the decisions `args` selects.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ListArgs,
) -> Result<Listed, CliError> {
    let filtered =
        args.current || args.ticket.is_some() || args.topic.is_some() || args.since.is_some();
    let filter = DecisionFilter {
        current: args.current,
        ticket: args.ticket,
        topic: args.topic,
        since: args.since,
    };
    let engine = crate::run_as::engine(dir, options)?;
    if args.full {
        let decisions = block_on(engine.decisions_full(&filter))?;
        return Ok(Listed::Full(Selected {
            list: List {
                decisions: decisions.into_iter().map(Full::from).collect(),
            },
            filtered,
        }));
    }
    let lines = block_on(engine.decisions(&filter))?;
    Ok(Listed::Index(Selected {
        list: index(&engine, lines)?,
        filtered,
    }))
}

/// The index lines `lines` as `nxs decision list` prints them: each ends with its handle in
/// Markdown, or with its object id where the local copy holds another decision of that handle.
pub(crate) fn index(
    engine: &Engine,
    lines: Vec<DecisionIndexLine>,
) -> Result<List<Line>, CliError> {
    let mut decisions = Vec::new();
    for line in lines {
        let shared = block_on(engine.decisions_with_handle(&line.handle))?.len() > 1;
        decisions.push(Line::new(line, shared));
    }
    Ok(List { decisions })
}
