//! `nxs ticket mentioned-by <key>` (RFC 0002, "Mentions", "Commands, JSON and the seam"): the
//! tickets that mention one, by key or object id, closed and archived ones included, as
//! `Engine::tickets` returns them for a `TicketQuery` whose `mentioning` names it. It takes the
//! flags v1's `nxf mention by` took (`crates/cli/src/lib.rs`, `MentionAction::By`): `--type`,
//! `--in`, `--label`, `--limit`, `--paginate` and `--token`, each as `list` reads it, and prints
//! the tickets as `list` does ([`Listed`]), in key order.

use std::path::Path;

use clap::Args;
use nexus_flow_seam::{DataDirError, Engine, Options, TicketQuery};

use super::list::{self, Listed};
use crate::block_on::block_on;
use crate::error::CliError;

/// The arguments of `nxs ticket mentioned-by`.
#[derive(Debug, Args)]
pub struct MentionedByArgs {
    /// The ticket the listed tickets mention, by key or object id.
    key: String,
    /// Only this type; repeat it for several.
    #[arg(long = "type")]
    types: Vec<String>,
    /// Only the children of this epic, by key or object id.
    #[arg(long = "in")]
    within: Option<String>,
    /// Only the tickets carrying this label.
    #[arg(long)]
    label: Option<String>,
    /// At most this many tickets, with the total besides.
    #[arg(long)]
    limit: Option<usize>,
    /// Hand out a token for the next page; needs --limit.
    #[arg(long)]
    paginate: bool,
    /// The token a previous page handed out; needs --paginate.
    #[arg(long)]
    token: Option<String>,
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: MentionedByArgs,
) -> Result<Listed, CliError> {
    let engine = block_on(Engine::open_with(dir, options()?))?;
    let (limited, paginate) = (args.limit.is_some(), args.paginate);
    let query = TicketQuery {
        mentioning: Some(args.key),
        types: args.types,
        within: args.within,
        label: args.label,
        limit: args.limit,
        paginate: args.paginate,
        token: args.token,
        ..TicketQuery::default()
    };
    let page = block_on(engine.tickets(query))?;
    Ok(list::listed(page, limited, paginate))
}
