//! `nxs sign-in [--stage prod|staging]` (RFC 0001, "Sync", **Signing in to manufakt.io.**;
//! NXS-403; RFC 0012, "What becomes of `nxs sign-in`"; NXS-536): signs the device in through
//! manufakt.io's connect page, which takes the browser through the broker with `nxs`'s PKCE
//! challenge back to its loopback ([`crate::manufaktio::connect`]), keeps the refresh token in the
//! key store and the access token in memory, then asks the backend for the account's identity and
//! acts on the answer ("Using manufakt.io's relay"):
//!
//! - unknown: the account the device holds becomes the person's (`kept`), or nxs creates one
//!   (`created`), and asks the backend for its admission at once, so the backend records its
//!   identity (RFC 0012, "Leg 1: the sign-in");
//! - known and the device's own: `same`;
//! - known and another: `pair`, with `left_behind` when the device holds an account of its own;
//!   the person pairs with `nxs device join`.
//!
//! An answer it cannot read creates nothing and records nothing, so a backend that was down
//! never makes a second account. Once signed in, the stage is kept in `device.toml` as
//! `[manufaktio] stage`, and the device syncs through the stage's relay, which `nxs sync` reaches
//! only with a relay token: the fixed relay is cleared, so no other command connects without one.
//!
//! The stage is the one `--stage` names, which must be one the build offers (RFC 0012, "Which
//! endpoints a build offers"); without it, the stage `nexus-flow.toml` names when the build offers
//! it, otherwise the first the build offers.

use std::path::Path;
use std::sync::Arc;

use clap::Args;
use nexus_flow_facade::{set_manufaktio, DataDirError, Engine, Options, Own};
use serde::Serialize;
use serde_json::Value;

use crate::block_on::block_on;
use crate::cmd::{sign_in_device, sign_in_grant};
use crate::error::{CliError, Kind};
use crate::manufaktio::broker::{self, BrokerError};
use crate::manufaktio::connect::{self, Callback, Run};
use crate::manufaktio::tokens::{CallError, Signed};
use crate::manufaktio::{Host, SignInItem, Stage};
use crate::output::Render;

/// The flags of `nxs sign-in`.
#[derive(Debug, Args)]
pub struct SignInArgs {
    /// manufakt.io's stage to sign in to, one this build offers: staging on an alpha or a beta,
    /// prod on a stable build; without it, the stage nexus-flow.toml names, or the build's.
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
    /// As pm: print the id of pm's grant, which a role session signs in under. With --device, as
    /// a role session: ask for a code under pm's grant <id>, which pm confirms.
    #[arg(long, value_name = "id", num_args = 0..=1, conflicts_with = "wait")]
    grant: Option<Option<String>>,
    /// As pm: confirm the code a role session printed for its sign-in under pm's grant. Add the
    /// session first with nxs member add, then confirm with --member <member id>.
    #[arg(long, value_name = "user_code", conflicts_with_all = ["device", "grant", "stage"])]
    confirm: Option<String>,
    /// With --confirm: the role session's member id, as nxs member add printed it, for which pm
    /// keeps the session grant, so nxs member remove revokes it.
    #[arg(long, value_name = "member", requires = "confirm")]
    member: Option<String>,
}

/// What `nxs sign-in` prints: a device's sign-in, a session's code or sign-in, pm's grant, or
/// pm's confirmation of a role session's code.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Printed {
    Device(SignedIn),
    Waiting(sign_in_device::Waiting),
    Session(sign_in_device::SignedIn),
    Grant(sign_in_grant::Grant),
    Confirmed(sign_in_grant::Confirmed),
}

impl Render for Printed {
    fn markdown(&self) -> String {
        match self {
            Printed::Device(p) => p.markdown(),
            Printed::Waiting(p) => p.markdown(),
            Printed::Session(p) => p.markdown(),
            Printed::Grant(p) => p.markdown(),
            Printed::Confirmed(p) => p.markdown(),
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
    if let Some(user_code) = &args.confirm {
        return sign_in_grant::confirm(host, options()?, user_code, args.member.as_deref())
            .map(Printed::Confirmed);
    }
    match (args.device, args.wait, args.grant) {
        (false, false, Some(None)) => sign_in_grant::grant(host, options()?).map(Printed::Grant),
        (false, _, Some(Some(_))) | (true, _, Some(None)) => Err(CliError {
            kind: Kind::Validation,
            msg: "pm prints its grant with nxs sign-in --grant; a role session asks under it with nxs sign-in --device --grant <id>".to_owned(),
        }),
        (true, true, _) => {
            sign_in_device::wait(host, options()?, args.timeout).map(Printed::Session)
        }
        (true, false, grant) => {
            let stage = args
                .stage
                .or_else(|| nexus_flow_facade::repository_stage(dir).ok().flatten())
                .unwrap_or_else(|| "prod".to_owned());
            let grant = grant.flatten();
            sign_in_device::code(dir, host, options()?, &stage, grant.as_deref())
                .map(Printed::Waiting)
        }
        _ => {
            let stage = chosen(dir, &host, args.stage.as_deref())?;
            let options = options()?;
            let opener = Arc::clone(&host);
            // `nxs sign-in` moves no space, so the page creates no account for it (RFC 0012).
            let (signed_in, callback, _) =
                through_connect(host, &options, stage, Own::Kept, move |url| {
                    open(&*opener, url)
                })?;
            callback.page("You are signed in to manufakt.io. You can close this tab.");
            Ok(Printed::Device(signed_in))
        }
    }
}

/// The stage `given` names, which must be one `host`'s build offers; without it, the stage the
/// `nexus-flow.toml` at or above `dir` names when the build offers it, else the build's first.
pub(crate) fn chosen(
    dir: &Path,
    host: &Arc<dyn Host>,
    given: Option<&str>,
) -> Result<Stage, CliError> {
    let offered = host.offered();
    let name = match given {
        Some(name) => name.to_owned(),
        None => nexus_flow_facade::repository_stage(dir)
            .ok()
            .flatten()
            .filter(|named| offered.contains(named))
            .or_else(|| offered.first().cloned())
            .unwrap_or_else(|| "prod".to_owned()),
    };
    let stage = host.stage(&name).ok_or_else(|| CliError {
        kind: Kind::Validation,
        msg: format!("{name:?} is not a stage of manufakt.io: use prod or staging"),
    })?;
    if !offered.contains(&name) {
        return Err(CliError {
            kind: Kind::Validation,
            msg: format!(
                "this build of nxs does not offer manufakt.io's {name} stage; it offers {}",
                offered.join(" and ")
            ),
        });
    }
    Ok(stage)
}

/// Opens `url` in the system browser `host` opens.
pub(crate) fn open(host: &dyn Host, url: &str) -> Result<(), CliError> {
    host.open_browser(url).map_err(|e| {
        broker_error(BrokerError::Browser(format!(
            "the system browser could not be opened: {e}"
        )))
    })
}

/// What `nxs sign-in` prints (RFC 0001, "Public surfaces this RFC brings").
#[derive(Debug, Serialize)]
pub struct SignedIn {
    pub(crate) stage: String,
    /// The person's account identity as the backend knows it; `null` when it knows none.
    pub(crate) account_identity: Option<String>,
    /// `created`, `kept`, `same` or `pair`.
    pub(crate) account: &'static str,
    /// Whether the device holds an account of its own that pairing would leave behind.
    pub(crate) left_behind: bool,
    /// The name the sign-in gives for the person, such as their email, which the setup shows.
    #[serde(skip)]
    pub(crate) name: Option<String>,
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

/// Signs the device in to `stage` through a run of manufakt.io's connect page (RFC 0012, "Leg 1:
/// the sign-in"): `hand_off` gets the connect URL, whose `own` says what the device's account
/// holds, to open or to show, and the browser comes back to the run's loopback. Settles the
/// account, keeps the refresh token and records the stage, and gives the callback, still open, for
/// the caller to answer, with the run, whose loopback still listens.
pub(crate) fn through_connect(
    host: Arc<dyn Host>,
    options: &Options,
    stage: Stage,
    own: Own,
    hand_off: impl FnOnce(&str) -> Result<(), CliError>,
) -> Result<(SignedIn, Callback, Run), CliError> {
    let endpoints = broker::discover(&stage).map_err(broker_error)?;
    let run = Run::new().map_err(broker_error)?;
    hand_off(&run.url(&stage, &host.host_name(), own.as_str()))?;
    let (tokens, callback) = run
        .signed_in(&stage, &endpoints, connect::WAIT)
        .map_err(broker_error)?;
    let refresh = tokens.refresh_token.clone().unwrap_or_default();
    let name = tokens.email();
    let signed = Signed::signed_in(
        Arc::clone(&host),
        stage.clone(),
        SignInItem::of(&stage.name, &options.data),
        endpoints,
        tokens.access_token,
    );
    let settled = settle(&host, options, &stage, &signed, &refresh);
    match settled {
        Ok(signed_in) => Ok((SignedIn { name, ..signed_in }, callback, run)),
        Err(e) => {
            callback.page("The sign-in did not finish. You can close this tab.");
            Err(e)
        }
    }
}

/// Asks the backend which account is the person's, keeps the refresh token, settles the account
/// as RFC 0001 has it, and records the stage.
fn settle(
    host: &Arc<dyn Host>,
    options: &Options,
    stage: &Stage,
    signed: &Signed,
    refresh: &str,
) -> Result<SignedIn, CliError> {
    let known = signed
        .call("relayApi.accountIdentity", &[])
        .map_err(unreadable)
        .and_then(|answer| known(&answer))?;
    host.keep_refresh_token(signed.item(), refresh)
        .map_err(CliError::from)?;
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
    if known.is_none() {
        // The backend records the identity with the admission it gives (RFC 0012, "Leg 1"); one
        // it does not give now, the first sync asks for again.
        if let Some(own) = block_on(Engine::device_account_with(options.clone()))? {
            let _ = signed.call(
                "relayApi.admission",
                &[serde_json::json!({ "identity": own })],
            );
        }
    }
    set_manufaktio(options, &stage.name)?;
    Ok(SignedIn {
        stage: stage.name.clone(),
        account_identity: known,
        account,
        left_behind,
        name: None,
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

pub(crate) fn broker_error(e: BrokerError) -> CliError {
    let kind = match e {
        BrokerError::Refused(_) => Kind::Forbidden,
        BrokerError::Unreachable(_) | BrokerError::Browser(_) => Kind::Io,
    };
    CliError {
        kind,
        msg: e.to_string(),
    }
}
