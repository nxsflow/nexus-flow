//! `nxs factory propose`, `proposals`, `proposal`, `decline`, `withdraw`, `accept` and `edit`
//! (RFC 0013, "Changing a rule", "Commands and the seam"): each through its `Engine` counterpart,
//! JSON by default and Markdown with `--md`. `propose --file -` and `edit --file -` read standard
//! input. Every writer of the repository space proposes; a person's device declines, accepts and
//! edits; the proposer withdraws.

use std::io::Read;
use std::path::Path;

use clap::Args;
use nexus_flow_facade::{
    DataDirError, FactoryChanged, FactoryEdit, FactoryProposal, FactoryProposalDetail,
    FactoryProposalStatus, NewFactoryProposal, Options,
};
use serde::Serialize;

use crate::block_on::block_on;
use crate::error::{CliError, Kind};
use crate::output::{Render, Style, Zone};

mod screen;

/// The arguments of `nxs factory propose`.
#[derive(Debug, Args)]
pub struct ProposeArgs {
    /// What it changes: a part, genesis, role:<name> (a new role when none exists) or
    /// retire-role:<name>.
    target: String,
    /// The whole proposed text as Markdown, a role's with its prime block as front matter: a
    /// file, or - for stdin. Not needed for retire-role:<name>.
    #[arg(long, value_name = "path | -")]
    file: Option<String>,
    /// Why, in one paragraph.
    #[arg(long)]
    why: String,
    /// The ticket it comes from, by key or object id.
    #[arg(long, value_name = "key")]
    ticket: Option<String>,
}

/// The arguments of `nxs factory proposals`.
#[derive(Debug, Args)]
pub struct ProposalsArgs {
    /// Only the proposals in this status: open, accepted, declined or withdrawn.
    #[arg(long)]
    status: Option<String>,
}

/// The arguments of `nxs factory proposal` and `nxs factory withdraw`.
#[derive(Debug, Args)]
pub struct KeyArgs {
    /// The proposal's key.
    key: String,
}

/// The arguments of `nxs factory edit`.
#[derive(Debug, Args)]
pub struct EditArgs {
    /// What it changes: a part, genesis or role:<name> (a new role when none exists).
    target: String,
    /// The whole new text as Markdown, a role's with its prime block as front matter: a file, or
    /// - for stdin.
    #[arg(long, value_name = "path | -")]
    file: String,
    /// Why, in one paragraph.
    #[arg(long)]
    why: String,
    /// The ticket it serves, by key or object id.
    #[arg(long, value_name = "key")]
    ticket: Option<String>,
    /// The version the text was written against, as `nxs factory show` prints it: when the target
    /// is at another version now, nothing is written and the edit fails with
    /// factory_version_moved. An edit made on another device and not synced yet goes unseen.
    #[arg(long, value_name = "version")]
    base: Option<String>,
}

/// What `nxs factory edit` prints: the target and its versions before and after.
#[derive(Debug, Serialize)]
pub struct Changed {
    target: String,
    previous: Option<String>,
    version: String,
}

/// The arguments of `nxs factory decline`.
#[derive(Debug, Args)]
pub struct DeclineArgs {
    /// The proposal's key.
    key: String,
    /// Why it is declined.
    #[arg(long)]
    why: String,
}

/// One proposal as `nxs factory propose`, `decline` and `withdraw` print it, and as each entry of
/// `nxs factory proposals`.
#[derive(Debug, Serialize)]
pub struct Proposal {
    key: String,
    target: String,
    status: &'static str,
    base_version: Option<String>,
    why: String,
    ticket: Option<String>,
    created_at: String,
    created_by: String,
    status_at: Option<String>,
    status_by: Option<String>,
    status_comment: Option<String>,
    body: String,
}

/// What `nxs factory proposals` prints.
#[derive(Debug, Serialize)]
pub struct Proposals {
    proposals: Vec<Proposal>,
}

/// What `nxs factory proposal` prints: the proposal, and what it changes in the text as it stands.
#[derive(Debug, Serialize)]
pub struct Shown {
    #[serde(flatten)]
    proposal: Proposal,
    /// The version of the target as it stands; `null` when it has no text, or the factory space is
    /// not held here.
    current_version: Option<String>,
    /// The unified diff from the text as it stands to the proposed one; `null` when the factory
    /// space is not held here.
    diff: Option<String>,
}

/// Writes the proposal `args` gives.
pub fn propose(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ProposeArgs,
    stdin: &mut dyn Read,
) -> Result<Proposal, CliError> {
    let markdown = match args.file.as_deref() {
        None => String::new(),
        Some(file) => text(dir, file, stdin)?,
    };
    let engine = crate::run_as::engine(dir, options)?;
    let written = block_on(engine.factory_propose(NewFactoryProposal {
        target: args.target,
        markdown,
        why: args.why,
        ticket: args.ticket,
    }))?;
    Ok(written.into())
}

/// The text of `file` in `dir`, or of standard input for `-`.
fn text(dir: &Path, file: &str, stdin: &mut dyn Read) -> Result<String, CliError> {
    if file == "-" {
        let mut text = String::new();
        stdin.read_to_string(&mut text).map_err(|e| CliError {
            kind: Kind::Io,
            msg: format!("stdin cannot be read as UTF-8 text: {e}"),
        })?;
        return Ok(text);
    }
    std::fs::read_to_string(dir.join(file)).map_err(|e| CliError {
        kind: Kind::Io,
        msg: format!("{file} cannot be read: {e}"),
    })
}

/// Accepts the proposal `args` names.
pub fn accept(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: KeyArgs,
) -> Result<Proposal, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    Ok(block_on(engine.factory_accept(&args.key))?.into())
}

/// Writes the person's text `args` gives.
pub fn edit(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: EditArgs,
    stdin: &mut dyn Read,
) -> Result<Changed, CliError> {
    let markdown = text(dir, &args.file, stdin)?;
    let engine = crate::run_as::engine(dir, options)?;
    let changed = block_on(engine.factory_edit(FactoryEdit {
        target: args.target,
        markdown,
        why: args.why,
        ticket: args.ticket,
        base_version: args.base,
    }))?;
    Ok(changed.into())
}

/// Lists the proposals, in the status `args` names.
pub fn proposals(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ProposalsArgs,
) -> Result<Proposals, CliError> {
    let status = match args.status.as_deref() {
        None => None,
        Some(text) => Some(FactoryProposalStatus::parse(text).ok_or_else(|| CliError {
            kind: Kind::Validation,
            msg: format!(
                "{text} is no status of a proposal: give open, accepted, declined or withdrawn"
            ),
        })?),
    };
    let engine = crate::run_as::engine(dir, options)?;
    let listed = block_on(engine.factory_proposals(status))?;
    Ok(Proposals {
        proposals: listed.into_iter().map(Proposal::from).collect(),
    })
}

/// Reads the proposal `args` names, with its diff.
pub fn proposal(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: KeyArgs,
) -> Result<Shown, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    Ok(block_on(engine.factory_proposal(&args.key))?.into())
}

/// Declines the proposal `args` names.
pub fn decline(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: DeclineArgs,
) -> Result<Proposal, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    Ok(block_on(engine.factory_decline(&args.key, &args.why))?.into())
}

/// Withdraws the proposal `args` names.
pub fn withdraw(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: KeyArgs,
) -> Result<Proposal, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    Ok(block_on(engine.factory_withdraw(&args.key))?.into())
}

impl From<FactoryProposal> for Proposal {
    fn from(p: FactoryProposal) -> Self {
        Proposal {
            key: p.key,
            target: p.target,
            status: p.status.as_str(),
            base_version: p.base_version,
            why: p.why,
            ticket: p.ticket,
            created_at: p.created_at,
            created_by: p.created_by,
            status_at: p.status_at,
            status_by: p.status_by,
            status_comment: p.status_comment,
            body: p.body,
        }
    }
}

impl From<FactoryChanged> for Changed {
    fn from(c: FactoryChanged) -> Self {
        Changed {
            target: c.target,
            previous: c.previous,
            version: c.version,
        }
    }
}

impl Render for Changed {
    fn markdown(&self) -> String {
        match &self.previous {
            Some(previous) => format!(
                "# {} · {}\n\nChanged from version {previous}.\n",
                self.target, self.version
            ),
            None => format!(
                "# {} · {}\n\nWritten as its first text.\n",
                self.target, self.version
            ),
        }
    }
}

impl From<FactoryProposalDetail> for Shown {
    fn from(d: FactoryProposalDetail) -> Self {
        Shown {
            proposal: d.proposal.into(),
            current_version: d.current_version,
            diff: d.diff,
        }
    }
}

impl Proposal {
    /// The proposal's head in Markdown: its key, target and status, and why.
    fn head(&self) -> String {
        let mut out = format!(
            "# {} · {} · {}\n\n{}\n\nProposed {} by {}",
            self.key, self.target, self.status, self.why, self.created_at, self.created_by
        );
        match &self.base_version {
            Some(base) => out.push_str(&format!(", against version {base}")),
            None => out.push_str(", against no text"),
        }
        out.push_str(".\n");
        if let Some(ticket) = &self.ticket {
            out.push_str(&format!("\nTicket: {ticket}\n"));
        }
        if let (Some(at), Some(by)) = (&self.status_at, &self.status_by) {
            out.push_str(&format!("\n{} {at} by {by}", capitalized(self.status)));
            match &self.status_comment {
                Some(comment) => out.push_str(&format!(": {comment}\n")),
                None => out.push_str(".\n"),
            }
        }
        out
    }
}

fn capitalized(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

impl Render for Proposal {
    fn markdown(&self) -> String {
        self.head()
    }

    fn pretty(&self, style: &Style) -> String {
        screen::proposal(self, style, Zone::Local)
    }
}

impl Render for Proposals {
    fn markdown(&self) -> String {
        if self.proposals.is_empty() {
            return "No proposal.\n".to_owned();
        }
        let mut out = String::from(
            "| Key | Target | Status | Proposed | Why |\n| --- | --- | --- | --- | --- |\n",
        );
        for p in &self.proposals {
            let why = p.why.lines().next().unwrap_or_default().replace('|', "\\|");
            out.push_str(&format!(
                "| {} | {} | {} | {} | {} |\n",
                p.key, p.target, p.status, p.created_at, why
            ));
        }
        out
    }

    fn pretty(&self, style: &Style) -> String {
        screen::proposals(self, style, Zone::Local)
    }
}

impl Render for Shown {
    fn markdown(&self) -> String {
        let mut out = self.proposal.head();
        match &self.diff {
            Some(diff) if diff.is_empty() => {
                out.push_str("\nIt changes nothing in the text as it stands.\n")
            }
            Some(diff) => {
                out.push_str("\nAgainst the text as it stands:\n\n```diff\n");
                out.push_str(diff);
                if !diff.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str("```\n");
            }
            None => out.push_str(
                "\nThe factory space is not held here, so the text as it stands is not compared.\n",
            ),
        }
        out
    }

    fn pretty(&self, style: &Style) -> String {
        screen::shown(self, style, Zone::Local)
    }
}

#[cfg(test)]
mod tests;
