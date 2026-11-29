//! `nxs ticket search <text>` (RFC 0002, "Commands, JSON and the seam"): the tickets whose title,
//! description, design, acceptance criteria or notes hold the text, ignoring case, as
//! `Engine::ticket_search` finds them, printed as `list` prints them without `--limit`: an array
//! of its rows, and its table with `--md`.

use std::path::Path;

use clap::Args;
use nexus_flow_seam::{DataDirError, Engine, Options};

use super::list::Listed;
use super::record::Row;
use crate::block_on::block_on;
use crate::error::CliError;

/// The arguments of `nxs ticket search`.
#[derive(Debug, Args)]
pub struct SearchArgs {
    /// The text to find, ignoring case.
    text: String,
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: SearchArgs,
) -> Result<Listed, CliError> {
    let engine = block_on(Engine::open_with(dir, options()?))?;
    let found = block_on(engine.ticket_search(&args.text))?;
    Ok(Listed::All(found.iter().map(Row::from).collect()))
}
