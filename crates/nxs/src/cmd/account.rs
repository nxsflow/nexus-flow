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
//! `nxs account confirm --yes|--no` (NXS-540) answers the check of the account this machine
//! paired into during `nxs sync`'s setup, when that setup ran without a terminal and left the
//! check waiting: `--yes` confirms the account, then syncs and writes the machine's own records;
//! `--no` leaves the account and fails with `account_not_confirmed`. A machine with no check
//! waiting fails with `not_found`.

use std::path::Path;
use std::sync::Arc;

use clap::{Args, Subcommand};
use nexus_flow_facade::{DataDirError, Engine, Options};
use serde::Serialize;

use crate::account_check;
use crate::block_on::block_on;
use crate::cmd::sync::setup;
use crate::error::{CliError, Kind};
use crate::manufaktio::Host;
use crate::output::Render;

/// The verbs of `nxs account`.
#[derive(Debug, Subcommand)]
pub enum AccountCommand {
    /// Print this device's account identity; with --md alone, for a relay's allowlist.
    Identity,
    /// Answer the check of the account this machine paired into: --yes when your trusted device
    /// confirmed the words, --no when it did not.
    Confirm(ConfirmArgs),
}

/// The arguments of `nxs account confirm`: exactly one of `--yes` and `--no`.
#[derive(Debug, Args)]
#[command(group(clap::ArgGroup::new("answer").required(true).multiple(false)))]
pub struct ConfirmArgs {
    /// Your trusted device confirmed the words.
    #[arg(long, group = "answer")]
    yes: bool,
    /// Your trusted device did not confirm the words: leave the account.
    #[arg(long, group = "answer")]
    no: bool,
}

/// What `nxs account` prints.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Printed {
    Identity(Identity),
    Confirmed { account_check: &'static str },
}

impl Render for Printed {
    fn markdown(&self) -> String {
        match self {
            Printed::Identity(identity) => identity.markdown(),
            Printed::Confirmed { .. } => {
                "Your account is confirmed, and this machine syncs with it.\n".to_owned()
            }
        }
    }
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

/// Runs `nxs account <verb>` in `dir`.
pub fn run(
    dir: &Path,
    host: Arc<dyn Host>,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: AccountCommand,
) -> Result<Printed, CliError> {
    match command {
        AccountCommand::Identity => identity(dir, options).map(Printed::Identity),
        AccountCommand::Confirm(args) => confirm(dir, &host, &options()?, args.yes),
    }
}

/// Answers the check that waits on this machine: `yes` confirms the account and finishes the
/// machine's joining, otherwise it leaves the account.
fn confirm(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: &Options,
    yes: bool,
) -> Result<Printed, CliError> {
    if account_check::read(options)?.is_none() {
        return Err(CliError {
            kind: Kind::NotFound,
            msg: "no account check waits on this machine".to_owned(),
        });
    }
    if !yes {
        return Err(account_check::leave(
            dir,
            options,
            "you answered that your trusted device did not confirm the words",
        ));
    }
    account_check::clear(options)?;
    setup::finish_join(dir, host, options)?;
    Ok(Printed::Confirmed {
        account_check: "confirmed",
    })
}

/// This device's account identity.
fn identity(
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
