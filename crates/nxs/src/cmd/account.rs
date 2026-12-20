//! `nxs account identity` (NXS-308): this device's account identity, 64 lowercase hex digits, as
//! `{"account_identity": …}` in JSON, and with `--md` alone on a line and nothing else, so it can
//! go straight into a relay's allowlist (`RELAY_ALLOWED_ACCOUNTS`). An error is the error object,
//! as for every command. The JSON of `nxs init`, `nxs device pair`, `nxs device join` and
//! `nxs member list` carries the same identity as `account_identity` (NXS-294).
//!
//! It reads the identity through `Engine::account_identity`, from the device's database, not from
//! the space's members: a device paired a moment ago has its account's identity before its copy
//! of the space lists it.
//!
//! `nxs account confirm-session` (NXS-575) checks, on a device of the account, that an agent
//! session joined it: see [`confirm_session`].

pub mod confirm_session;

use std::path::Path;

use clap::Subcommand;
use nexus_flow_facade::{DataDirError, Engine, Options};
use serde::Serialize;

use crate::block_on::block_on;
use crate::error::{CliError, Kind};
use crate::output::Render;

/// The verbs of `nxs account`.
#[derive(Debug, Subcommand)]
pub enum AccountCommand {
    /// Print this device's account identity; with --md alone, for a relay's allowlist.
    Identity,
    /// Check, in a terminal, that an agent session joined this device's account: type the words
    /// the session shows at the positions this device asks for.
    ConfirmSession,
}

/// What `nxs account identity` prints.
#[derive(Debug, Serialize)]
pub struct Identity {
    account_identity: String,
}

impl Render for Identity {
    /// The bare identity and a newline: valid Markdown, and safe to copy into an allowlist.
    fn markdown(&self) -> String {
        format!("{}\n", self.account_identity)
    }
}

/// Runs `nxs account identity` in `dir`.
pub fn identity(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Result<Identity, CliError> {
    let engine = block_on(Engine::open_with(dir, options()?))?;
    let account_identity = engine.account_identity().ok_or_else(|| CliError {
        kind: Kind::NotFound,
        msg: "this device belongs to no account yet: finish `nxs device join` first".to_owned(),
    })?;
    Ok(Identity { account_identity })
}
