//! `nxs decision add` (RFC 0003, "Writing a decision"), through the seam's
//! `Engine::decision_add`: it writes a decision with its topics, subjects and supersessions in one
//! change, and prints it in full, as `nxs decision show` does. Each refusal names its problem and
//! writes nothing. `author` is not a flag: it is always the writer's member id.
//!
//! The handle is not unique (RFC 0003, "Handles"): when the local copy holds another decision of
//! the same handle, the decision is written all the same, and a warning on stderr names the
//! decisions that share it, through `Engine::decisions_with_handle`.

use std::path::{Path, PathBuf};

use clap::Args;
use nexus_flow_facade::{DataDirError, NewDecision, Options};

use super::record::{Full, Recorded};
use crate::block_on::block_on;
use crate::error::{CliError, Kind};

/// The arguments of `nxs decision add`. The required ones are checked by the seam, so that a
/// missing one is refused with the same message as an empty one.
#[derive(Debug, Args)]
pub struct AddArgs {
    /// The decision, stated in one line of at most 200 characters.
    #[arg(long, default_value = "")]
    title: String,
    /// Why it was decided.
    #[arg(long, default_value = "")]
    why: String,
    /// The options not taken.
    #[arg(long, default_value = "")]
    instead_of: String,
    /// A lowercase tag; at least one.
    #[arg(long = "topic", value_name = "tag")]
    topics: Vec<String>,
    /// A key like ka.42 or a range like ka.13..ka.23, or a ticket id like NEX-22 or a range like
    /// "NEX-6 to NEX-13"; the first names the handle.
    #[arg(long = "ticket", value_name = "label")]
    tickets: Vec<String>,
    /// A decision this one supersedes, by handle or object id.
    #[arg(long = "supersedes", value_name = "handle or id")]
    supersedes: Vec<String>,
    /// The https URL of the pull request whose code the decision describes.
    #[arg(long, value_name = "url")]
    pr: Option<String>,
    /// Who decided. Left out, it is the writer's role from its role record; a writer whose role
    /// record says owner, or that has no role record, must give it.
    #[arg(long, value_name = "text")]
    decided_by: Option<String>,
    /// The day it was decided, YYYY-MM-DD; today's in UTC when left out.
    #[arg(long, value_name = "YYYY-MM-DD")]
    date: Option<String>,
    /// The handle's slug instead of the title's.
    #[arg(long)]
    slug: Option<String>,
    /// The text below the fields, as Markdown.
    #[arg(long, value_name = "text", conflicts_with = "body_file")]
    body: Option<String>,
    /// A file that holds the text below the fields.
    #[arg(long, value_name = "path")]
    body_file: Option<PathBuf>,
}

/// Writes the decision `args` gives, and returns it with the warnings to print.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: AddArgs,
) -> Result<(Recorded, Vec<String>), CliError> {
    let body = match (args.body, &args.body_file) {
        (Some(body), _) => Some(body),
        (None, Some(path)) => Some(read(&dir.join(path))?),
        (None, None) => None,
    };
    let decision = NewDecision {
        title: args.title,
        why: args.why,
        instead_of: args.instead_of,
        topics: args.topics,
        tickets: args.tickets,
        supersedes: args.supersedes,
        pr: args.pr,
        decided_by: args.decided_by,
        date: args.date,
        slug: args.slug,
        body,
    };
    let engine = crate::run_as::engine(dir, options)?;
    let added = block_on(engine.decision_add(decision))?;
    let others: Vec<String> = block_on(engine.decisions_with_handle(&added.handle))?
        .into_iter()
        .filter(|id| *id != added.id)
        .collect();
    let warnings = if others.is_empty() {
        Vec::new()
    } else {
        vec![format!(
            "the handle {} is taken already in the local copy by {}; the decision is written all \
             the same, and its object id {} names it",
            added.handle,
            others.join(", "),
            added.id
        )]
    };
    Ok((Recorded(Full::from(added)), warnings))
}

fn read(path: &Path) -> Result<String, CliError> {
    std::fs::read_to_string(path).map_err(|e| CliError {
        kind: Kind::Io,
        msg: format!("the body file {} cannot be read: {e}", path.display()),
    })
}
