//! `nxs ticket ref <key> (--serves | --cites) <target> [--label <text>] [--remove]` (RFC 0002,
//! "References out of the space"): adds a reference from the ticket out of its space, or removes
//! it, through `Engine::ticket_ref`, and prints the ticket as `nxs ticket show` prints it, in a terminal one line
//! ([`Done`]). The
//! checks are the store's: `--serves` takes a goal of the coordination space (RFC 0005, "A ticket
//! serves a goal").

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{DataDirError, NewReference, Options};

use super::record::{Done, Verb};
use crate::block_on::block_on;
use crate::error::CliError;

/// The arguments of `nxs ticket ref`.
#[derive(Debug, Args)]
#[command(group = clap::ArgGroup::new("kind").required(true).args(["serves", "cites"]))]
pub struct RefArgs {
    /// The ticket's key, such as ka.42, or its object id.
    key: String,
    /// A goal the ticket serves: its key, such as cb.3, or its object id in the coordination
    /// space.
    #[arg(long, value_name = "goal")]
    serves: Option<String>,
    /// Another repository's ticket the ticket cites: <space id>/<object id>, or a key of a
    /// ticket in another space this member holds.
    #[arg(long, value_name = "target")]
    cites: Option<String>,
    /// The target's readable name, such as nocentraldb ka.12; nxs writes one itself for a target
    /// it holds, and a goal's key and title for a goal.
    #[arg(long, value_name = "text")]
    label: Option<String>,
    /// Remove the ticket's reference of this kind to the target instead of adding it.
    #[arg(long)]
    remove: bool,
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: RefArgs,
) -> Result<Done, CliError> {
    let (kind, target) = match (args.serves, args.cites) {
        (Some(goal), _) => ("serves", goal),
        (None, Some(ticket)) => ("cites", ticket),
        (None, None) => unreachable!("clap requires --serves or --cites"),
    };
    let verb = Verb::Referenced {
        kind: kind.to_owned(),
        target: target.clone(),
        removed: args.remove,
    };
    let reference = NewReference {
        kind: kind.to_owned(),
        target,
        label: args.label,
        remove: args.remove,
    };
    let engine = crate::run_as::engine(dir, options)?;
    let ticket = block_on(engine.ticket_ref(&args.key, reference))?;
    Ok(Done {
        verb,
        record: ticket.into(),
    })
}
