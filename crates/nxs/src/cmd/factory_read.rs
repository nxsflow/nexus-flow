//! `nxs factory list`, `nxs factory show <target> [--at <version>]` and `nxs factory history
//! <target>` (RFC 0013, "Commands and the seam"): each prints what its `Engine` counterpart reads
//! from the repository's factory space, JSON by default and Markdown with `--md`. `show --md`
//! prints the text itself, so it can be piped into a file. A role session, whose database is no
//! member of the factory space, reads `show` from pm's copies once it holds them; without them it
//! is refused with `factory_space_not_held`.

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{
    DataDirError, FactoryChange, FactoryHistory, FactoryPart, FactoryText, Options,
};
use serde::Serialize;

use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::{Render, Style, Zone};

mod screen;

/// The arguments of `nxs factory show`.
#[derive(Debug, Args)]
pub struct ShowArgs {
    /// The part: factory, config, status-note, merge-gate-rules, merge-gate-prompt,
    /// merge-gate-schema, genesis or role:<name>.
    target: String,
    /// An earlier version, rebuilt from the history.
    #[arg(long, value_name = "version")]
    at: Option<String>,
}

/// The arguments of `nxs factory history`.
#[derive(Debug, Args)]
pub struct HistoryArgs {
    /// The part, written as `nxs factory show` takes it.
    target: String,
}

/// What `nxs factory list` prints.
#[derive(Debug, Serialize)]
pub struct List {
    parts: Vec<Part>,
}

#[derive(Debug, Serialize)]
struct Part {
    target: String,
    version: String,
    changed_at: Option<String>,
    changed_by: Option<String>,
    /// The key of the proposal open for the part; `null` when none is.
    open: Option<String>,
}

/// What `nxs factory show` prints.
#[derive(Debug, Serialize)]
pub struct Show {
    target: String,
    version: String,
    /// `factory_space`, or `ad_hoc_copy` for a role session reading pm's copy.
    source: &'static str,
    /// Whether this is the text as it stands, not an earlier version.
    current: bool,
    markdown: String,
}

/// What `nxs factory history` prints.
#[derive(Debug, Serialize)]
pub struct History {
    target: String,
    /// The version of the text as it stands.
    version: String,
    /// Whether the text was edited after the newest change, without a record.
    unrecorded: bool,
    /// Newest first.
    changes: Vec<Change>,
}

#[derive(Debug, Serialize)]
struct Change {
    previous: Option<String>,
    version: String,
    gap: bool,
    at: String,
    by: String,
    source: String,
    why: String,
    proposal: Option<String>,
    ticket: Option<String>,
    diff: String,
}

/// Reads every part.
pub fn list(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Result<List, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let parts = block_on(engine.factory_parts())?;
    Ok(List {
        parts: parts.into_iter().map(Part::from).collect(),
    })
}

/// Reads the text `args` names.
pub fn show(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ShowArgs,
) -> Result<Show, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let text = block_on(engine.factory_part(&args.target, args.at.as_deref()))?;
    Ok(Show::from(text))
}

/// Reads the history of the part `args` names.
pub fn history(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: HistoryArgs,
) -> Result<History, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let history = block_on(engine.factory_history(&args.target))?;
    Ok(History::from(history))
}

impl From<FactoryPart> for Part {
    fn from(p: FactoryPart) -> Self {
        Part {
            target: p.target,
            version: p.version,
            changed_at: p.changed_at,
            changed_by: p.changed_by,
            open: p.open,
        }
    }
}

impl From<FactoryText> for Show {
    fn from(t: FactoryText) -> Self {
        Show {
            target: t.target,
            version: t.version,
            source: t.source.as_str(),
            current: t.current,
            markdown: t.markdown,
        }
    }
}

impl From<FactoryHistory> for History {
    fn from(h: FactoryHistory) -> Self {
        History {
            target: h.target,
            version: h.version,
            unrecorded: h.unrecorded,
            changes: h.changes.into_iter().map(Change::from).collect(),
        }
    }
}

impl From<FactoryChange> for Change {
    fn from(c: FactoryChange) -> Self {
        Change {
            previous: c.previous,
            version: c.version,
            gap: c.gap,
            at: c.at,
            by: c.by,
            source: c.source,
            why: c.why,
            proposal: c.proposal,
            ticket: c.ticket,
            diff: c.diff,
        }
    }
}

impl Render for List {
    fn markdown(&self) -> String {
        if self.parts.is_empty() {
            return "The factory space holds no rules yet.\n".to_owned();
        }
        let mut out = String::from(
            "| Part | Version | Changed | By | Open proposal |\n| --- | --- | --- | --- | --- |\n",
        );
        for p in &self.parts {
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} |\n",
                p.target,
                p.version,
                p.changed_at.as_deref().unwrap_or("–"),
                p.changed_by.as_deref().unwrap_or("–"),
                p.open.as_deref().unwrap_or("–"),
            ));
        }
        out
    }

    fn pretty(&self, style: &Style) -> String {
        screen::list(self, style, Zone::Local)
    }
}

impl Render for Show {
    /// The text itself, ending in a newline.
    fn markdown(&self) -> String {
        if self.markdown.is_empty() || self.markdown.ends_with('\n') {
            self.markdown.clone()
        } else {
            format!("{}\n", self.markdown)
        }
    }

    /// The text itself, as `--md` prints it, with the control characters another member may
    /// have written escaped.
    fn pretty(&self, _style: &Style) -> String {
        self.markdown()
            .lines()
            .map(|line| format!("{}\n", crate::cmd::pretty::printable(line)))
            .collect()
    }
}

impl Render for History {
    fn markdown(&self) -> String {
        let mut out = format!("# History of {}\n\nVersion {}", self.target, self.version);
        if self.unrecorded {
            out.push_str(", edited after the newest change without a record");
        }
        out.push_str(".\n");
        if self.changes.is_empty() {
            out.push_str("\nNo change is recorded.\n");
        }
        for c in &self.changes {
            out.push_str(&format!(
                "\n## {} → {}\n\n{} by {} ({})",
                c.previous.as_deref().unwrap_or("(none)"),
                c.version,
                c.at,
                c.by,
                c.source
            ));
            if c.gap {
                out.push_str(", after a gap: the version before is not the change before's");
            }
            out.push_str(".\n\n");
            out.push_str(&c.why);
            out.push('\n');
            if let Some(proposal) = &c.proposal {
                out.push_str(&format!("\nProposal: {proposal}\n"));
            }
            if let Some(ticket) = &c.ticket {
                out.push_str(&format!("\nTicket: {ticket}\n"));
            }
            if !c.diff.is_empty() {
                out.push_str("\n```diff\n");
                out.push_str(&c.diff);
                if !c.diff.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str("```\n");
            }
        }
        out
    }

    fn pretty(&self, style: &Style) -> String {
        screen::history(self, style, Zone::Local)
    }
}

#[cfg(test)]
mod tests;
