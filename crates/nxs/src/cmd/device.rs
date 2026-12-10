//! `nxs device join --request`, `nxs device join --answer <code>` and `nxs device pair
//! <invitation>` (RFC 0001, "Joining a further device", "Public surfaces this RFC brings"),
//! through the seam's `Engine::device_join_request`, `device_join_complete` and `device_pair`.
//!
//! Each prints `member_id`, `account_fingerprint`, `account_identity` and `state`, `waiting` or
//! `paired`, with the text the next step takes (decided by the owner, NXS-275). The identity, 64
//! lowercase hex digits, is what a relay's allowlist admits the account by (NXS-294):
//!
//! - `join --request`, on the new device, opens its database for pairing and adds `invitation`,
//!   which `device pair` takes. `member_id` is `null` until NoCentralDB can say it (RFC 0001,
//!   R16), and `account_fingerprint` and `account_identity` are `null`: the device has no account
//!   yet. A device that belongs to an account already is refused with `conflict`, naming what
//!   would stay behind; with `--leave-account` it opens a new database for pairing beside it, in
//!   `device-<n>/`, which nxs opens from then on, and the old one stays untouched (RFC 0001,
//!   "Sync"; NXS-408).
//! - `pair`, on a device of the account, pairs the new device and adds `answer`, which `join
//!   --answer` takes. NoCentralDB adds the new device as admin to every space where this device
//!   is an admin, and this device writes its record there with its own role; `member_id` is the
//!   new device's, `null` when it was added to no space.
//! - `join --answer`, on the new device, completes the pairing and adds `invitation`, which now
//!   carries the account's certificate, for an admin of another space to add it with `nxs member
//!   add`.

use std::path::Path;

use clap::{Args, Subcommand};
use nexus_flow_facade::{DataDirError, DeviceJoining, DevicePaired, Engine, Options};
use serde::Serialize;

use crate::block_on::block_on;
use crate::cmd::pretty::{fields, short};
use crate::error::CliError;
use crate::output::{Render, Style};

/// The verbs of `nxs device`.
#[derive(Debug, Subcommand)]
pub enum DeviceCommand {
    /// On a new device: print its invitation with --request, or complete its pairing with
    /// --answer.
    Join(JoinArgs),
    /// On a device of the account: pair the new device of the invitation, and print the answer.
    Pair(PairArgs),
}

/// The arguments of `nxs device join`: exactly one of `--request` and `--answer`, and
/// `--leave-account` only with `--request`.
#[derive(Debug, Args)]
#[command(group(clap::ArgGroup::new("verb").required(true).multiple(false)))]
pub struct JoinArgs {
    /// Open this device's database for pairing, and print its invitation.
    #[arg(long, group = "verb")]
    request: bool,
    /// Complete this device's pairing with the answer `nxs device pair` printed (`ncdb-pair-…`).
    #[arg(long, value_name = "code", group = "verb")]
    answer: Option<String>,
    /// With --request: pair beside the account this device holds, into a new database; the old
    /// one stays on the device untouched, and nxs no longer opens it.
    #[arg(long, requires = "request", conflicts_with = "answer")]
    leave_account: bool,
}

/// The arguments of `nxs device pair`.
#[derive(Debug, Args)]
pub struct PairArgs {
    /// The invitation `nxs device join --request` printed (`ncdb-invite-…`).
    invitation: String,
}

/// What `nxs device` prints.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Printed {
    /// The new device, from `join`.
    Joining {
        member_id: Option<String>,
        account_fingerprint: Option<String>,
        account_identity: Option<String>,
        state: &'static str,
        invitation: String,
    },
    /// The device `pair` paired.
    Paired {
        member_id: Option<String>,
        account_fingerprint: Option<String>,
        account_identity: Option<String>,
        state: &'static str,
        answer: String,
    },
}

/// Runs `nxs device <verb>` in `dir`.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    command: DeviceCommand,
) -> Result<Printed, CliError> {
    Ok(match command {
        DeviceCommand::Join(JoinArgs {
            answer: None,
            leave_account: true,
            ..
        }) => block_on(Engine::device_join_leave_account_with(dir, options()?))?.into(),
        DeviceCommand::Join(JoinArgs { answer: None, .. }) => {
            block_on(Engine::device_join_request_with(dir, options()?))?.into()
        }
        DeviceCommand::Join(JoinArgs {
            answer: Some(answer),
            ..
        }) => block_on(Engine::device_join_complete_with(dir, options()?, &answer))?.into(),
        DeviceCommand::Pair(args) => {
            let engine = crate::run_as::engine(dir, options)?;
            block_on(engine.device_pair(&args.invitation))?.into()
        }
    })
}

impl From<DeviceJoining> for Printed {
    fn from(joining: DeviceJoining) -> Self {
        Printed::Joining {
            member_id: joining.member_id,
            account_fingerprint: joining.account_fingerprint,
            account_identity: joining.account_identity,
            state: joining.state.as_str(),
            invitation: joining.invitation,
        }
    }
}

impl From<DevicePaired> for Printed {
    fn from(paired: DevicePaired) -> Self {
        Printed::Paired {
            member_id: paired.member_id,
            account_fingerprint: paired.account_fingerprint,
            account_identity: paired.account_identity,
            state: paired.state.as_str(),
            answer: paired.answer,
        }
    }
}

impl Render for Printed {
    fn markdown(&self) -> String {
        let shown = |value: &Option<String>, missing: &str| match value {
            Some(value) => format!("`{value}`"),
            None => missing.to_owned(),
        };
        match self {
            Printed::Joining {
                member_id,
                account_fingerprint,
                account_identity,
                state,
                invitation,
            } => {
                let next = if *state == "waiting" {
                    "Hand the invitation to one of your devices, which pairs it with `nxs device pair`; then run `nxs device join --answer <code>` here."
                } else {
                    "This device belongs to the account. An admin of a space it is not in yet adds it with `nxs member add <invitation>`."
                };
                format!(
                    "- member_id {}\n- account_fingerprint {}\n- account_identity {}\n- state {state}\n- invitation `{invitation}`\n\n{next}\n",
                    shown(member_id, "unknown yet"),
                    shown(account_fingerprint, "none yet"),
                    shown(account_identity, "none yet"),
                )
            }
            Printed::Paired {
                member_id,
                account_fingerprint,
                account_identity,
                state,
                answer,
            } => format!(
                "- member_id {}\n- account_fingerprint {}\n- account_identity {}\n- state {state}\n- answer `{answer}`\n\nHand the answer to the new device, which completes its pairing with `nxs device join --answer <code>`.\n",
                shown(member_id, "unknown: it was added to no space"),
                shown(account_fingerprint, "none"),
                shown(account_identity, "none"),
            ),
        }
    }

    /// The state as the first line, the member and the account's fingerprint aligned, the code
    /// whole on a line of its own, and the next step; the identity only with `-v`.
    fn pretty(&self, style: &Style) -> String {
        match self {
            Printed::Joining {
                state, invitation, ..
            } if *state == "waiting" => format!(
                "○ waiting to be paired\n\n{invitation}\n\n{}{}",
                style.hint(
                    "pair it on a device of your account with",
                    "nxs device pair <invitation>"
                ),
                style.hint("then run here", "nxs device join --answer <code>")
            ),
            Printed::Joining {
                member_id,
                account_fingerprint,
                account_identity,
                invitation,
                ..
            } => format!(
                "{}\n\n{}\n{invitation}\n\n{}",
                style.ok("✓ this device belongs to the account"),
                account(
                    style,
                    member_id,
                    "unknown yet",
                    account_fingerprint,
                    account_identity
                ),
                style.hint(
                    "an admin of a space it is not in yet adds it with",
                    "nxs member add <invitation>"
                )
            ),
            Printed::Paired {
                member_id,
                account_fingerprint,
                account_identity,
                answer,
                ..
            } => format!(
                "{}\n\n{}\n{answer}\n\n{}",
                style.ok("✓ paired the new device"),
                account(
                    style,
                    member_id,
                    "added to no space",
                    account_fingerprint,
                    account_identity
                ),
                style.hint(
                    "hand the answer to the new device, which completes its pairing with",
                    "nxs device join --answer <code>"
                )
            ),
        }
    }
}

/// A device's member and its account's fingerprint aligned, and with `-v` the identity.
fn account(
    style: &Style,
    member: &Option<String>,
    no_member: &str,
    fingerprint: &Option<String>,
    identity: &Option<String>,
) -> String {
    let mut shown = vec![
        (
            "member",
            member
                .as_deref()
                .map_or_else(|| style.dim(no_member), |m| short(style, m)),
        ),
        (
            "fingerprint",
            fingerprint.clone().unwrap_or_else(|| style.dim("none")),
        ),
    ];
    if style.verbose {
        shown.push((
            "identity",
            identity.clone().unwrap_or_else(|| style.dim("none")),
        ));
    }
    fields(style, &shown)
}

#[cfg(test)]
mod tests;
