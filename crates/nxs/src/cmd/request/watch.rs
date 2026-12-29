//! `nxs request watch [--once]` (RFC 0009, "Learning of a request"), through
//! `Engine::request_watch`. It keeps the member's database open, so it syncs while it runs, and
//! writes one JSON line per event as it comes, in every output format, since the lines are what
//! an adapter reads: `change`, `origin`, `request` as `nxs request list` prints it, and `entry`,
//! the thread entry the change wrote, or `null` ([`Line`]).
//!
//! It runs until the database's change event ends, or until a line cannot be written, as when
//! the reader closed the pipe; either ends it with status 0. With `--once` it exits with status 0
//! after the first change another member made, once that line is written: a framework that
//! re-invokes a session when a background command exits wakes the session through it.

use std::io::Write;
use std::path::Path;
use std::sync::Arc;

use clap::Args;
use nexus_flow_facade::{DataDirError, Error, Options, Origin, RequestChange, RequestEvent};
use serde::Serialize;

use super::open_relayed;
use super::record::{Entry, Row};
use crate::block_on::block_on;
use crate::error::CliError;
use crate::manufaktio::Host;

/// The arguments of `nxs request watch`.
#[derive(Debug, Args)]
pub struct WatchArgs {
    /// Exit with status 0 after the first change another member made, once it is printed.
    #[arg(long)]
    once: bool,
}

/// One line of `nxs request watch`, with its keys in the order RFC 0009 lists them.
#[derive(Debug, Serialize)]
pub struct Line {
    change: &'static str,
    origin: &'static str,
    request: Row,
    entry: Option<Entry>,
}

impl From<RequestEvent> for Line {
    fn from(event: RequestEvent) -> Self {
        Line {
            change: event.change.as_str(),
            origin: match event.origin {
                Origin::Local => "local",
                Origin::Remote => "remote",
            },
            request: event.request.into(),
            entry: event.entry.map(Entry::from),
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
        let mut watch = engine.request_watch(&repository).await?;
        while let Some(event) = watch.next().await {
            let event = event.map_err(Error::from)?;
            let last = args.once
                && event.origin == Origin::Remote
                && event.change != RequestChange::Snapshot;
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
