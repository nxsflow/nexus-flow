//! `nxs ticket next`, `ready`, `blocked`, `deferred`, `closed`, `archived` and `recap` (RFC 0002,
//! "Commands, JSON and the seam"): v1's lanes, with v1's flags, each the `TicketQuery` of its
//! lane, `next` through `Engine::ticket_next` and the others through `Engine::tickets`. Each
//! prints its tickets as `list` prints them ([`listed`]): an array, and for `next` with
//! `--limit` an object with the items and the total, with `--paginate` also the token and the
//! restart. `recap` shows the [`RECAP`] newest closes unless `--limit` says otherwise, and prints
//! them as an array, as v1's `recap` did.

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{DataDirError, Engine, Options, TicketQuery};

use super::list::{listed, Listed, Next};
use crate::block_on::block_on;
use crate::error::CliError;

/// How many closes `recap` shows without `--limit`, as v1's.
const RECAP: usize = 10;

/// The arguments of `nxs ticket next`.
#[derive(Debug, Default, Args)]
pub struct NextArgs {
    /// The time to read readiness and defer dates at, RFC 3339; now by default.
    #[arg(long)]
    now: Option<String>,
    /// Only the tickets carrying this label.
    #[arg(long)]
    label: Option<String>,
    /// Only this type; repeat it for several.
    #[arg(long = "type")]
    types: Vec<String>,
    /// Only the children of this epic, by key or object id.
    #[arg(long = "in")]
    within: Option<String>,
    /// rank (tiered, the default) or id (key order, untiered).
    #[arg(long)]
    sort: Option<String>,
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

/// The arguments of `nxs ticket ready` and `nxs ticket deferred`.
#[derive(Debug, Args)]
pub struct AtArgs {
    /// The time to read readiness and defer dates at, RFC 3339; now by default.
    #[arg(long)]
    now: Option<String>,
    /// The order: for ready, rank (the default) or id; for deferred, defer (soonest defer date
    /// first, the default), id or rank.
    #[arg(long)]
    sort: Option<String>,
}

/// The arguments of `nxs ticket blocked`, `closed` and `archived`.
#[derive(Debug, Args)]
pub struct SortArgs {
    /// The order: for blocked, rank (the default) or id; for closed, closed (newest close first,
    /// the default), id or rank; for archived, archived (newest archive first, the default), id
    /// or rank.
    #[arg(long)]
    sort: Option<String>,
}

/// The arguments of `nxs ticket recap`.
#[derive(Debug, Args)]
pub struct RecapArgs {
    /// At most this many closes; 10 by default.
    #[arg(long)]
    limit: Option<usize>,
    /// Only the tickets closed at this time or later, RFC 3339, such as 2026-11-01.
    #[arg(long)]
    since: Option<String>,
}

/// A lane and its flags.
pub enum Lane {
    Next(NextArgs),
    Ready(AtArgs),
    Blocked(SortArgs),
    Deferred(AtArgs),
    Closed(SortArgs),
    Archived(SortArgs),
    Recap(RecapArgs),
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    lane: Lane,
) -> Result<Listed, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let named = |lane: &str, query: TicketQuery| TicketQuery {
        lane: Some(lane.to_owned()),
        ..query
    };
    let at = |lane: &str, args: AtArgs| {
        named(
            lane,
            TicketQuery {
                now: args.now,
                sort: args.sort,
                ..TicketQuery::default()
            },
        )
    };
    let sorted = |lane: &str, args: SortArgs| {
        named(
            lane,
            TicketQuery {
                sort: args.sort,
                ..TicketQuery::default()
            },
        )
    };
    let query = match lane {
        Lane::Next(args) => return next(&engine, args),
        Lane::Ready(args) => at("ready", args),
        Lane::Blocked(args) => sorted("blocked", args),
        Lane::Deferred(args) => at("deferred", args),
        Lane::Closed(args) => sorted("closed", args),
        Lane::Archived(args) => sorted("archived", args),
        Lane::Recap(args) => named(
            "recap",
            TicketQuery {
                limit: Some(args.limit.unwrap_or(RECAP)),
                since: args.since,
                ..TicketQuery::default()
            },
        ),
    };
    let page = block_on(engine.tickets(query))?;
    Ok(listed(page, false, false))
}

/// What `nxs ticket next --limit <limit>` prints: `nxs prime`'s tickets part for `tickets: next`.
pub(crate) fn next_limited(engine: &Engine, limit: usize) -> Result<Next, CliError> {
    let args = NextArgs {
        limit: Some(limit),
        ..NextArgs::default()
    };
    next(engine, args).map(Next)
}

/// `nxs ticket next` with `args`, through `Engine::ticket_next`.
fn next(engine: &Engine, args: NextArgs) -> Result<Listed, CliError> {
    let (limited, paginate) = (args.limit.is_some(), args.paginate);
    let query = TicketQuery {
        now: args.now,
        label: args.label,
        types: args.types,
        within: args.within,
        sort: args.sort,
        limit: args.limit,
        paginate: args.paginate,
        token: args.token,
        ..TicketQuery::default()
    };
    let page = block_on(engine.ticket_next(query))?;
    Ok(listed(page, limited, paginate))
}
