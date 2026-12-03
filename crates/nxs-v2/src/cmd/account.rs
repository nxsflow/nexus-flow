//! `nxs account identity` (NXS-308): this device's account identity, 64 lowercase hex digits, on
//! a line of its own and nothing else, so it can go straight into a relay's allowlist
//! (`RELAY_ALLOWED_ACCOUNTS`). It prints the same line with or without `--md`; an error is the
//! error object, as for every command. The JSON of `nxs init`, `nxs device pair`, `nxs device
//! join` and `nxs member list` carries the same identity as `account_identity` (NXS-294).
//!
//! It reads the identity through `Engine::account_identity`, from the device's database, not from
//! the space's members: a device paired a moment ago has its account's identity before its copy
//! of the space lists it.

use std::path::Path;

use clap::Subcommand;
use nexus_flow_seam::{DataDirError, Engine, Options};

use crate::block_on::block_on;
use crate::error::{CliError, Kind};

/// The verbs of `nxs account`.
#[derive(Debug, Subcommand)]
pub enum AccountCommand {
    /// Print this device's account identity alone, for a relay's allowlist.
    Identity,
}

/// Runs `nxs account <verb>` in `dir` and returns the line it prints.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: AccountCommand,
) -> Result<String, CliError> {
    let AccountCommand::Identity = command;
    let engine = block_on(Engine::open_with(dir, options()?))?;
    let identity = engine.account_identity().ok_or_else(|| CliError {
        kind: Kind::NotFound,
        msg: "this device belongs to no account yet: finish `nxs device join` first".to_owned(),
    })?;
    Ok(format!("{identity}\n"))
}
