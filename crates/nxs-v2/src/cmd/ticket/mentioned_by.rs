//! `nxs ticket mentioned-by <key>` (RFC 0002, "Mentions", "Commands, JSON and the seam"): the
//! tickets that mention one, by key or object id, with `list`'s filters, order and page, as
//! `Engine::tickets` returns them for a `TicketQuery` whose `mentioning` names it. It prints them
//! as `list` does ([`Listed`]).

use std::path::Path;

use clap::Args;
use nexus_flow_seam::{DataDirError, Engine, Options, TicketQuery};

use super::list::{self, ListArgs, Listed};
use crate::block_on::block_on;
use crate::error::CliError;

/// The arguments of `nxs ticket mentioned-by`.
#[derive(Debug, Args)]
pub struct MentionedByArgs {
    /// The ticket the listed tickets mention, by key or object id.
    key: String,
    #[command(flatten)]
    list: ListArgs,
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: MentionedByArgs,
) -> Result<Listed, CliError> {
    let engine = block_on(Engine::open_with(dir, options()?))?;
    let query = TicketQuery {
        mentioning: Some(args.key),
        ..list::query(args.list)
    };
    let (limited, paginate) = (query.limit.is_some(), query.paginate);
    let page = block_on(engine.tickets(query))?;
    Ok(list::listed(page, limited, paginate))
}
