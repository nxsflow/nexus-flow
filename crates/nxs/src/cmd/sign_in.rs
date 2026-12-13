//! `nxs sign-in [--stage prod|staging]` (RFC 0001, "Sync", **Signing in to manufakt.io.**;
//! NXS-403): signs the device in through the system browser with PKCE and a loopback redirect,
//! keeps the refresh token in the key store and the access token in memory, then asks the
//! backend for the account's identity and acts on the answer ("Using manufakt.io's relay"):
//!
//! - unknown: the account the device holds becomes the person's (`kept`), or nxs creates one
//!   (`created`); the first admission the backend signs records its identity;
//! - known and the device's own: `same`;
//! - known and another: `pair`, with `left_behind` when the device holds an account of its own;
//!   the person pairs with `nxs device join`.
//!
//! An answer it cannot read creates nothing and records nothing, so a backend that was down
//! never makes a second account. Once signed in, the stage is kept in `device.toml` as
//! `[manufaktio] stage`, and the device syncs through the stage's relay, which `nxs sync` reaches
//! only with a relay token: the fixed relay is cleared, so no other command connects without one.

use std::path::Path;
use std::sync::Arc;

use clap::Args;
use nexus_flow_facade::{set_manufaktio, DataDirError, Engine, Options};
use serde::Serialize;
use serde_json::Value;

use crate::block_on::block_on;
use crate::cmd::sign_in_device;
use crate::error::{CliError, Kind};
use crate::manufaktio::broker::{self, BrokerError};
use crate::manufaktio::tokens::{CallError, Signed};
use crate::manufaktio::{Host, KeyStoreError};
use crate::output::Render;

/// The flags of `nxs sign-in`.
#[derive(Debug, Args)]
pub struct SignInArgs {
    /// manufakt.io's stage to sign in to: prod or staging; prod without it.
    #[arg(long, value_name = "stage", conflicts_with = "wait")]
    stage: Option<String>,
    /// Sign the session NXS_SESSION names in with a device code, for a machine without a
    /// browser: print the code the person confirms, and return.
    #[arg(long)]
    device: bool,
    /// Wait until the person confirmed the session's device code, and keep its sign-in.
    #[arg(long, requires = "device")]
    wait: bool,
    /// Stop waiting after this many seconds; the code keeps waiting.
    #[arg(long, value_name = "seconds", requires = "wait")]
    timeout: Option<u64>,
}

/// What `nxs sign-in` prints: a device's sign-in, or a session's code or sign-in.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Printed {
    Device(SignedIn),
    Waiting(sign_in_device::Waiting),
    Session(sign_in_device::SignedIn),
}

impl Render for Printed {
    fn markdown(&self) -> String {
        match self {
            Printed::Device(p) => p.markdown(),
            Printed::Waiting(p) => p.markdown(),
            Printed::Session(p) => p.markdown(),
        }
    }
}

/// Runs `nxs sign-in` in `dir` with `host`: through the browser, or with `--device` as a session.
pub fn run(
    dir: &Path,
    host: Arc<dyn Host>,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: SignInArgs,
) -> Result<Printed, CliError> {
    let stage = args.stage.as_deref().unwrap_or("prod");
    match (args.device, args.wait) {
        (true, true) => sign_in_device::wait(host, options()?, args.timeout).map(Printed::Session),
        (true, false) => sign_in_device::code(dir, host, options()?, stage).map(Printed::Waiting),
        _ => browser(host, options, stage).map(Printed::Device),
    }
}

/// What `nxs sign-in` prints (RFC 0001, "Public surfaces this RFC brings").
#[derive(Debug, Serialize)]
pub struct SignedIn {
    stage: String,
    /// The person's account identity as the backend knows it; `null` when it knows none.
    account_identity: Option<String>,
    /// `created`, `kept`, `same` or `pair`.
    account: &'static str,
    /// Whether the device holds an account of its own that pairing would leave behind.
    left_behind: bool,
}

impl Render for SignedIn {
    fn markdown(&self) -> String {
        let account = match self.account {
            "created" => "nxs created this device's account; it becomes your manufakt.io account at the first sync".to_owned(),
            "kept" => "the account this device holds becomes your manufakt.io account at the first sync".to_owned(),
            "same" => "this device already holds your manufakt.io account".to_owned(),
            _ => {
                let behind = match self.left_behind {
                    true => " The account this device holds now stays behind: only `nxs device join --request --leave-account` pairs beside it.",
                    false => "",
                };
                format!("your manufakt.io account is another device's: pair this device into it with `nxs device join`.{behind}")
            }
        };
        let identity = match &self.account_identity {
            Some(identity) => format!("- account identity `{identity}`\n"),
            None => String::new(),
        };
        format!(
            "- signed in to manufakt.io's {} stage\n{identity}- {account}\n",
            self.stage
        )
    }
}

/// Signs the device in through the system browser `host` opens.
fn browser(
    host: Arc<dyn Host>,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    name: &str,
) -> Result<SignedIn, CliError> {
    let stage = host.stage(name).ok_or_else(|| CliError {
        kind: Kind::Validation,
        msg: format!("{name:?} is not a stage of manufakt.io: use prod or staging"),
    })?;
    let options = options()?;
    let endpoints = broker::discover(&stage).map_err(broker_error)?;
    let tokens = broker::sign_in(host.as_ref(), &stage, &endpoints).map_err(broker_error)?;
    let refresh = tokens.refresh_token.clone().unwrap_or_default();
    let signed = Signed::signed_in(
        Arc::clone(&host),
        stage.clone(),
        endpoints,
        tokens.access_token,
    );
    let known = signed
        .call("relayApi.accountIdentity", None)
        .map_err(unreadable)
        .and_then(|answer| known(&answer))?;
    host.keep_refresh_token(&stage.name, &refresh)
        .map_err(key_store)?;
    let own = block_on(Engine::device_account_with(options.clone()))?;
    let (account, left_behind) = match (&known, &own) {
        (None, Some(_)) => ("kept", false),
        (None, None) => {
            block_on(Engine::device_account_create_with(options.clone()))?;
            ("created", false)
        }
        (Some(identity), Some(own)) if identity == own => ("same", false),
        (Some(_), own) => ("pair", own.is_some()),
    };
    set_manufaktio(&options, &stage.name)?;
    Ok(SignedIn {
        stage: stage.name,
        account_identity: known,
        account,
        left_behind,
    })
}

/// The identity in a `relayApi.accountIdentity` answer: `None` for `{known: false}`.
pub(crate) fn known(answer: &Value) -> Result<Option<String>, CliError> {
    match (answer["known"].as_bool(), answer["identity"].as_str()) {
        (Some(false), _) => Ok(None),
        (Some(true), Some(identity))
            if identity.len() == 64 && identity.chars().all(|c| c.is_ascii_hexdigit()) =>
        {
            Ok(Some(identity.to_ascii_lowercase()))
        }
        _ => Err(unreadable(CallError::Unavailable(
            "its answer is not {known, identity}".to_owned(),
        ))),
    }
}

/// The backend's answer could not be read: nothing is created or recorded.
fn unreadable(e: CallError) -> CliError {
    CliError {
        kind: Kind::Io,
        msg: format!(
            "the browser sign-in worked, but manufakt.io's backend did not say which account is yours ({e}), so nxs created and recorded nothing: run nxs sign-in again later"
        ),
    }
}

fn broker_error(e: BrokerError) -> CliError {
    let kind = match e {
        BrokerError::Refused(_) => Kind::Forbidden,
        BrokerError::Unreachable(_) | BrokerError::Browser(_) => Kind::Io,
    };
    CliError {
        kind,
        msg: e.to_string(),
    }
}

fn key_store(e: KeyStoreError) -> CliError {
    CliError {
        kind: Kind::NoKeyStore,
        msg: e.to_string(),
    }
}
