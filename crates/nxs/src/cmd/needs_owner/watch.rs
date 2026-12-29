//! `nxs needs-owner watch [--once] [--mine]` (RFC 0014, "Learning of an answer without polling"),
//! through `Engine::board_watch`. It keeps the member's database open, so it syncs while it runs,
//! and writes one JSON line per event as it comes, in every output format: `change`, `origin`,
//! `entry` as `nxs needs-owner list` prints it, and `reply`, the thread item the change wrote, or
//! `null`; RFC 0009's line, with the entry in place of the request.
//!
//! It runs until the database's change event ends, or until a line cannot be written, as when the
//! reader closed the pipe; either ends it with status 0. With `--once` it exits with status 0
//! after the first change another member made, once that line is written.

use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use clap::Args;
use nexus_flow_facade::{BoardEvent, DataDirError, EntryChange, Error, Options, Origin};
use serde::Serialize;

use super::open_relayed;
use super::record::{Reply, Row};
use crate::block_on::block_on;
use crate::error::CliError;
use crate::manufaktio::Host;

/// The arguments of `nxs needs-owner watch`.
#[derive(Debug, Args)]
pub struct WatchArgs {
    /// Exit with status 0 after the first change another member made, once it is printed.
    #[arg(long)]
    once: bool,
    /// Only the entries this repository posted.
    #[arg(long)]
    mine: bool,
}

/// One line of the watch, with its keys in the order RFC 0014 lists them.
#[derive(Debug, Serialize)]
pub struct Line {
    change: &'static str,
    origin: &'static str,
    entry: Row,
    reply: Option<Reply>,
}

impl From<BoardEvent> for Line {
    fn from(event: BoardEvent) -> Self {
        Line {
            change: event.change.as_str(),
            origin: match event.origin {
                Origin::Local => "local",
                Origin::Remote => "remote",
            },
            entry: event.entry.into(),
            reply: event.reply.map(Reply::from),
        }
    }
}

/// Writes the watch's lines to `out` until it ends.
pub fn watch(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: WatchArgs,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let (engine, repository) = open_relayed(dir, host, options)?;
    block_on(async {
        let mut watch = engine.board_watch(repository.as_ref(), args.mine).await?;
        while let Some(event) = watch.next().await {
            let event = event.map_err(Error::from)?;
            let last = args.once
                && event.origin == Origin::Remote
                && event.change != EntryChange::Snapshot;
            let mut line = serde_json::to_string(&Line::from(event)).expect("a line serializes");
            line.push('\n');
            if out
                .write_all(line.as_bytes())
                .and_then(|()| out.flush())
                .is_err()
                || last
            {
                break;
            }
        }
        Ok(())
    })
}
