//! `nxs sync` (RFC 0001, "Sync"): `--relay <url>` sets the relay of the member it runs as in the
//! data directory; `--status` reports the sync state from the local database without the network;
//! `--watch` keeps the database open, and so syncing, until the process is stopped; otherwise it
//! waits until nothing is behind or unconfirmed, bounded by `--timeout <seconds>`.
//!
//! It runs as the session `NXS_SESSION` names, when it names one, and then opens that session's
//! database from the environment, as `nxs session end` does, never the device's: a session's
//! machine, such as a cloud container, has no device (NXS-230). Otherwise it runs as the device.
//! A paired session in a checkout whose `nexus-flow.toml` names no space takes the space
//! manufakt.io's page added it to and writes the file first ([`session_space`]; NXS-623).
//!
//! A device or a session signed in to manufakt.io whose relay is its stage's syncs through the
//! relay function, which gets a relay token from the stage's backend before each connect: the
//! device with its key store's sign-in (NXS-403), the session with its sign-in file (RFC 0011,
//! "Reaching manufakt.io's relay"; NXS-404). Any other relay gets no token.
//!
//! A device with nothing set up, no relay of its own and no sign-in to manufakt.io, gets the
//! setup: through the menu in a terminal, or for `--stage` also without one, with one line per
//! step (RFC 0012; NXS-536, NXS-563, [`setup`]). A device whose sign-in lapsed is offered a new
//! one in a terminal. A device signed in to another stage than `nexus-flow.toml` names is
//! refused with `conflict`.

use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::Duration;

use clap::Args;
use nexus_flow_facade::{
    set_relay, set_relay_from_env, Admission, DataDirError, DeviceSettings, Engine, Error, Options,
    RelayUrl, SessionFiles, SessionId, SyncError, SyncStatus,
};
use serde::Serialize;

use crate::block_on::block_on;
use crate::cmd::genesis_copy;
use crate::cmd::pretty::count;
use crate::cmd::session::Ask;
use crate::error::{CliError, Kind};
use crate::manufaktio::relay::RelayToken;
use crate::manufaktio::session::SessionSignIn;
use crate::manufaktio::{Host, Stage};
use crate::output::{Format, Render, Style};

mod lines;
mod menu;
mod merge;
mod pretty;
mod raw;
mod session_space;
mod setup;
mod space;
mod stop;

use lines::{Lines, Out};

/// The variable that names the session a command runs as.
const NXS_SESSION: &str = "NXS_SESSION";

/// How long `--watch` waits in one look before it looks again, and rests once synced.
const WATCH_STEP: Duration = Duration::from_secs(1);

/// The flags of `nxs sync`.
#[derive(Debug, Clone, Args)]
pub struct SyncArgs {
    /// Keep the database open, and so syncing, until stopped.
    #[arg(long, conflicts_with_all = ["status", "timeout"])]
    watch: bool,
    /// Report the sync state from the local database, without the network.
    #[arg(long, conflicts_with = "timeout")]
    status: bool,
    /// Stop waiting after this many seconds, report what is still behind, and fail.
    #[arg(long, value_name = "seconds")]
    timeout: Option<u64>,
    /// Set the relay the member syncs through, in the data directory: the session's NXS_SESSION
    /// names, otherwise this device's.
    #[arg(long, value_name = "url")]
    relay: Option<String>,
    /// Set up sync through manufakt.io's stage, one this build offers, without the menu, on a
    /// device with nothing set up; also without a terminal.
    #[arg(long, value_name = "stage", conflicts_with_all = ["relay", "status", "watch"])]
    stage: Option<String>,
}

/// What `nxs sync` prints (RFC 0001, "Public surfaces this RFC brings").
#[derive(Debug, Serialize)]
pub struct Status {
    /// The member's id; `null` while the database holds none of the repository's spaces.
    member: Option<String>,
    /// The relay the member syncs through; `null` in island mode.
    relay: Option<String>,
    /// Whether the device's sign-in to manufakt.io holds: `signed_in` or `required`, from what
    /// the last renewal of its relay token recorded; `null` on a member that does not sync
    /// through manufakt.io's relay (NXS-403).
    sign_in: Option<&'static str>,
    /// When a session's sign-in to manufakt.io ends, in RFC 3339 UTC: `nxs`'s estimate, 7 days
    /// after the confirmation or the last refresh and at most 30 days after the confirmation;
    /// `null` on a device and on a session not signed in (RFC 0011; RFC 0012, "Long-running
    /// sessions").
    signed_in_until: Option<String>,
    /// How the member's last call of manufakt.io's `relayApi.admission` ended, which `nxs` asks
    /// for a new space the relay does not admit; `None` on a member that does not sync through
    /// manufakt.io's relay or never asked. In the markdown and on the screen only: the JSON keeps
    /// its keys (NXS-502, NXS-394).
    #[serde(skip)]
    admission: Option<AdmissionOutput>,
    /// This member's changes no relay has confirmed yet.
    unconfirmed: u64,
    /// When a sync last found nothing behind or unconfirmed, in RFC 3339 UTC; `null` until then.
    synced_at: Option<String>,
    /// The spaces whose changes the relay refused, such as a space whose creator the relay does
    /// not allow; empty when it refused nothing (NXS-228).
    refused: Vec<Refused>,
    /// The spaces `nexus-flow.toml` names beside the repository space that this member is not in,
    /// which the sync did not wait for, such as the coordination space for a pm paired before it
    /// existed (NXS-652); empty when there is none.
    not_added: Vec<NotAdded>,
    /// The checkout's `nexus-flow.toml` named another coordination than the repository space's
    /// record, or none, and this sync rewrote it from the record (RFC 0013, "The coordination join
    /// lives in the spaces"; NXS-643); `null` when they agree or there is no record.
    coordination_file_stale: Option<CoordinationFileStale>,
    /// The step from git into the space (RFC 0004, "Output"): absent when the step did not run,
    /// `null` when it failed, which `warning` then says on stderr.
    #[serde(skip_serializing_if = "Option::is_none")]
    genesis: Option<Option<genesis_copy::Report>>,
    #[serde(skip)]
    warning: Option<String>,
    /// What the setup set up, when this run set up sync, or the space it found or created for a
    /// checkout whose `nexus-flow.toml` named none (RFC 0012, "The output"); absent on every other
    /// sync.
    #[serde(skip_serializing_if = "Option::is_none")]
    setup: Option<SetUp>,
}

/// What `setup` holds: the whole setup, or `space` alone on a later sync that found or created the
/// space (RFC 0012, "The output").
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum SetUp {
    Whole(setup::Setup),
    Space { space: space::Space },
}

impl Status {
    /// The warning a failed step from git into the space prints on stderr, in `format`.
    pub fn warnings(&self, format: Format) -> Vec<u8> {
        self.warning
            .iter()
            .map(|w| format.warning(w))
            .collect::<String>()
            .into_bytes()
    }
}

/// How a call of `relayApi.admission` ended: never the identity it asked for, nor the admission.
#[derive(Debug)]
pub struct AdmissionOutput {
    /// `issued`, `refused` or `unavailable`.
    outcome: &'static str,
    /// The backend's HTTP status, for a refusal.
    status: Option<u16>,
    /// The backend's error name, for a refusal.
    error: Option<String>,
}

impl From<Admission> for AdmissionOutput {
    fn from(admission: Admission) -> Self {
        AdmissionOutput {
            outcome: admission.outcome.as_str(),
            status: admission.status,
            error: admission.error,
        }
    }
}

impl fmt::Display for AdmissionOutput {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.status, &self.error) {
            (Some(status), Some(error)) => write!(f, "answered {status} {error}"),
            (Some(status), None) => write!(f, "answered {status}"),
            _ => match self.outcome {
                "issued" => f.write_str("gave an admission"),
                _ => f.write_str("could not be reached"),
            },
        }
    }
}

/// A space `nexus-flow.toml` names that this member is not in, which the sync did not wait for
/// (NXS-652).
#[derive(Debug, Serialize)]
pub struct NotAdded {
    space: String,
    /// The space's kind, such as `coordination`.
    kind: &'static str,
    /// Always `not_added`.
    code: &'static str,
    /// What to do about it.
    hint: String,
}

impl NotAdded {
    pub fn new(space: String, kind: &'static str) -> NotAdded {
        NotAdded {
            hint: format!(
                "this member is not in the {kind} space, so nxs did not wait for it: a person's device that is an admin there adds it with `nxs member add <invitation> --role <role>`, pm with the invitation `nxs session invitation` prints"
            ),
            space,
            kind,
            code: "not_added",
        }
    }
}

/// What `coordination_file_stale` holds: the file is a cache of the record, which every command
/// already followed (NXS-643).
#[derive(Debug, Serialize)]
pub struct CoordinationFileStale {
    /// Always `coordination_file_stale`.
    code: &'static str,
    /// The coordination the file named; `null` when it named none.
    file: Option<String>,
    /// The coordination the repository space's record names.
    record: String,
    /// Whether this sync rewrote the file to name `record`.
    rewritten: bool,
    /// What to do about it.
    hint: String,
}

impl From<nexus_flow_facade::CoordinationFileStale> for CoordinationFileStale {
    fn from(stale: nexus_flow_facade::CoordinationFileStale) -> Self {
        let record = stale.record.to_string();
        let hint = match stale.rewritten {
            true => "nexus-flow.toml now names the coordination the repository space records; commit the change so the team's clones agree".to_owned(),
            false => format!(
                "nxs cannot rewrite this nexus-flow.toml's layout: set coordination = \"{record}\" under [space] by hand; commands follow the record until then"
            ),
        };
        CoordinationFileStale {
            code: "coordination_file_stale",
            file: stale.file,
            record,
            rewritten: stale.rewritten,
            hint,
        }
    }
}

/// One space whose changes the relay refused.
#[derive(Debug, Serialize)]
pub struct Refused {
    space: String,
    /// The relay's code for the space's first refused change, such as `not_allowed`.
    code: String,
    /// How many of this member's changes in the space the relay refused.
    changes: u64,
    /// What the code means, for the markdown and the screen; the JSON has the code alone.
    #[serde(skip)]
    reason: Option<&'static str>,
}

/// Runs `nxs sync` in `dir`; `None` when the person cancelled the setup in its menu.
pub fn run(
    dir: &Path,
    host: Arc<dyn Host>,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: SyncArgs,
    ask: Ask<'_>,
) -> Result<Option<Status>, CliError> {
    let relay = args.relay.as_deref().map(relay_url).transpose()?;
    if std::env::var_os(NXS_SESSION).is_some_and(|v| !v.is_empty()) {
        return as_session(dir, host, options, relay, args).map(Some);
    }
    let options = options()?;
    if let Some(relay) = &relay {
        set_relay(&options, relay)?;
    }
    if args.status {
        let stage = signed_in_stage(&host, &options)?;
        let status = block_on(Engine::sync_status_with(dir, options))?.into();
        return Ok(Some(with_stage_relay(status, stage)));
    }
    // The lines of the setup and of a new sign-in go to the terminal, else to stderr (RFC 0012,
    // "The output").
    let Ask {
        typed,
        screen,
        color,
        process,
        stdin,
        out,
        ..
    } = ask;
    let out = match screen {
        true => Out::Screen(out),
        false => Out::Stderr(host.stderr()),
    };
    let mut lines = Lines::new(out, typed && screen, process, color);
    let set_up = match relay.is_none() && setup::needed(&options)? {
        true => match setup::run(
            dir,
            &host,
            &options,
            args.stage.as_deref(),
            stdin,
            &mut lines,
        )? {
            Some(set_up) => Some(set_up),
            None => return Ok(None),
        },
        false if args.stage.is_some() => {
            return Err(CliError {
                kind: Kind::Conflict,
                msg: "sync is set up on this device already; --stage chooses the stage only while nothing is set up: run nxs sign-out first to choose another".to_owned(),
            })
        }
        false => None,
    };
    let stage = signed_in_stage(&host, &options)?;
    if let Some(stage) = &stage {
        if let Some(named) = nexus_flow_facade::repository_stage(dir).ok().flatten() {
            if named != stage.name {
                return Err(setup::other_stage(&stage.name, &named));
            }
        }
    }
    // A copy the setup paired beside and did not merge yet is merged before the repository syncs:
    // the account's spaces are caught up again, since the space to merge into may have reached the
    // relay only after the setup's catch-up, then it merges, or a merge that stopped is carried on
    // (RFC 0012, "Nothing is lost if it stops").
    if set_up.is_none() && block_on(Engine::device_merge_waiting_with(dir, options.clone()))? {
        match merge::after_pairing(dir, &host, &options, stdin, &mut lines)? {
            merge::Merge::Done(_) => {}
            merge::Merge::Cancelled => return Ok(None),
            merge::Merge::NoSpace => return Err(merge::no_space()),
        }
    }
    // A checkout whose `nexus-flow.toml` names no space gets the account's space of its origin,
    // or a new one, once the device is in the account (RFC 0012, "The space, found or created").
    let found = match nexus_flow_facade::repository_space(dir)? {
        Some(_) => None,
        None => match space::find_or_create(dir, &host, &options, stdin, &mut lines)? {
            Some(found) => Some(found),
            None => return Ok(None),
        },
    };
    if set_up.is_some() {
        lines.wait("Syncing");
    }
    let (engine, token) = device_engine(dir, &host, options.clone())?;
    let synced = match through(engine, token, args.clone()) {
        Err(e) if e.kind == Kind::SignInRequired && lines.live() => {
            let Some(stage) = signed_in_stage(&host, &options)? else {
                return Err(e);
            };
            setup::sign_in_again(&host, &options, stage, stdin, &mut lines)?;
            let (engine, token) = device_engine(dir, &host, options)?;
            through(engine, token, args)
        }
        Err(e) if e.kind == Kind::SignInRequired => Err(CliError {
            kind: e.kind,
            msg: format!("{}, or run nxs sync in a terminal to sign in there", e.msg),
        }),
        other => other,
    };
    let mut status = with_stage_relay(synced?, stage);
    if set_up.is_some() {
        let relay = status.relay.as_deref().unwrap_or("the relay");
        lines.done(&format!("In sync with {relay}"));
    }
    status.setup = match (set_up, found) {
        (Some(mut whole), found) => {
            if let Some((space, stage_written)) = found {
                whole.space = Some(space);
                whole.stage_written |= stage_written;
            }
            Some(SetUp::Whole(whole))
        }
        (None, Some((space, _))) => Some(SetUp::Space { space }),
        (None, None) => None,
    };
    Ok(Some(status))
}

/// `status`, with the relay of the stage the device signed in to when it has no relay of its own:
/// the engine knows only the device's own relay setting (NXS-549).
fn with_stage_relay(mut status: Status, stage: Option<Stage>) -> Status {
    if let (None, Some(stage)) = (&status.relay, stage) {
        status.relay = Some(stage.relay);
    }
    status
}

/// The device's engine in `dir`, with the data directory and keys `options` gives, syncing
/// through the relay function of its stage when it is signed in to manufakt.io and syncs through
/// that stage's relay, as every device command that reaches the relay opens it (NXS-516); with the
/// relay token it syncs through, if any.
pub(crate) fn device_engine(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: Options,
) -> Result<(Engine, Option<Arc<RelayToken>>), CliError> {
    let token = relay_token(host, &options)?;
    let engine = block_on(Engine::open_with(dir, options))?;
    Ok((relayed(engine, token.as_ref())?, token))
}

/// [`device_engine`] for a checkout whose `nexus-flow.toml` names a space, else
/// [`account_engine`]: the device's database open on no space, as the setup's leg 2 needs it where
/// `nxs init` never ran (RFC 0012, "The space, found or created").
pub(crate) fn engine_for(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: Options,
) -> Result<(Engine, Option<Arc<RelayToken>>), CliError> {
    match nexus_flow_facade::repository_space(dir)? {
        Some(_) => device_engine(dir, host, options),
        None => account_engine(host, &options),
    }
}

/// Waits on `engine`, already syncing through the relay function of `token` when there is one, as
/// [`wait`] does, and says what manufakt.io answered when the relay refused.
fn through(
    engine: Engine,
    token: Option<Arc<RelayToken>>,
    args: SyncArgs,
) -> Result<Status, CliError> {
    wait(engine, args).map_err(|e| with_relay_answer(e, token.as_ref()))
}

/// `e`, with what manufakt.io answered when the relay refused, as [`through`] says it.
pub(crate) fn with_relay_answer(e: CliError, token: Option<&Arc<RelayToken>>) -> CliError {
    match token {
        Some(token) if e.kind == Kind::Refused => {
            let e = with_admission(e, token.last_admission());
            match token.other_identity() {
                true => other_identity(e),
                false => e,
            }
        }
        _ => e,
    }
}

/// A `refused` that also says how this sync's last call of `relayApi.admission` ended, when it
/// made one (NXS-502).
fn with_admission(e: CliError, admission: Option<Admission>) -> CliError {
    let Some(admission) = admission.map(AdmissionOutput::from) else {
        return e;
    };
    CliError {
        kind: e.kind,
        msg: format!("{}; manufakt.io's relayApi.admission {admission}", e.msg),
    }
}

/// `engine`, syncing through the relay function of `token` when there is one.
fn relayed(engine: Engine, token: Option<&Arc<RelayToken>>) -> Result<Engine, CliError> {
    let Some(token) = token else {
        return Ok(engine);
    };
    let (url, admission) = (Arc::clone(token), Arc::clone(token));
    Ok(block_on(engine.with_relay(
        move || url.url(),
        move |identity| admission.admission(identity),
    ))?)
}

/// The engine of the session `NXS_SESSION` names, from the environment, syncing through its relay
/// function when it is signed in to manufakt.io and its relay is the stage's, as `nxs session end`
/// opens it (RFC 0011, "Reaching manufakt.io's relay"); `options` names the data directory of its
/// sign-in file, and without it the session gets no token. Without `dir`, it opens on no space
/// and without a checkout, as pm's session in a checkout whose `nexus-flow.toml` names no space
/// yet ([`Engine::open_member`]).
pub(crate) fn session_engine_in(
    dir: Option<&Path>,
    host: &Arc<dyn Host>,
    options: Option<&Options>,
) -> Result<Engine, CliError> {
    let token = match options {
        Some(options) => session_relay_token(Arc::clone(host), options.clone())?,
        None => None,
    };
    let engine = match dir {
        Some(dir) => block_on(Engine::open(dir))?,
        None => block_on(Engine::open_member())?,
    };
    relayed(engine, token.as_ref())
}

/// [`session_engine_in`] in the checkout at or above `dir`.
pub(crate) fn session_engine(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: Option<&Options>,
) -> Result<Engine, CliError> {
    session_engine_in(Some(dir), host, options)
}

/// A `refused` whose admission manufakt.io's backend refused with 409
/// `RelayAdmissionOtherIdentity`: the person's account is another device's, which `nxs sign-in`
/// then reports as `pair` and `left_behind` (RFC 0001, "The backend's three calls"; NXS-408).
fn other_identity(e: CliError) -> CliError {
    CliError {
        kind: e.kind,
        msg: format!(
            "{}; manufakt.io knows another account of yours, created on another device: run nxs sign-in to see how this device pairs into it",
            e.msg
        ),
    }
}

/// The device's database open on no space, without a checkout, syncing through the relay function
/// of its stage when it is signed in to manufakt.io and syncs through that stage's relay, else
/// through its own relay: what brings the account's spaces in for a checkout whose
/// `nexus-flow.toml` names none (RFC 0012, "The space, found or created"); with the relay token it
/// syncs through, if any.
pub(crate) fn account_engine(
    host: &Arc<dyn Host>,
    options: &Options,
) -> Result<(Engine, Option<Arc<RelayToken>>), CliError> {
    let token = relay_token(host, options)?;
    let engine = block_on(Engine::open_device_with(options.clone()))?;
    Ok((relayed(engine, token.as_ref())?, token))
}

/// The relay token of a device signed in to manufakt.io whose relay is its stage's; `None` for
/// any other relay, which gets no token (RFC 0001, "The backend's three calls").
fn relay_token(
    host: &Arc<dyn Host>,
    options: &Options,
) -> Result<Option<Arc<RelayToken>>, CliError> {
    let Some(stage) = signed_in_stage(host, options)? else {
        return Ok(None);
    };
    Ok(Some(RelayToken::new(
        Arc::clone(host),
        stage,
        options.clone(),
    )))
}

/// The stage a device signed in to, when it syncs through that stage's relay: signed in, and no
/// relay of its own set since.
pub(crate) fn signed_in_stage(
    host: &Arc<dyn Host>,
    options: &Options,
) -> Result<Option<Stage>, CliError> {
    let settings = DeviceSettings::read(&options.data).map_err(Error::from)?;
    match (settings.manufaktio, settings.relay) {
        (Some(manufaktio), None) => Ok(host.stage(&manufaktio.stage)),
        _ => Ok(None),
    }
}

/// Runs `nxs sync` in `dir` as the session `NXS_SESSION` names, from the environment.
fn as_session(
    dir: &Path,
    host: Arc<dyn Host>,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    relay: Option<RelayUrl>,
    args: SyncArgs,
) -> Result<Status, CliError> {
    if let Some(relay) = &relay {
        set_relay_from_env(relay)?;
    }
    if args.status {
        return Ok(block_on(Engine::sync_status(dir))?.into());
    }
    let options = options()?;
    // A checkout whose `nexus-flow.toml` names no space gets the space manufakt.io's page added
    // the session to (RFC 0012, "What the session's `nxs sync` does").
    let found = match nexus_flow_facade::repository_space(dir)? {
        Some(_) => None,
        None => session_space::found(dir, &host, &options, args.timeout)?,
    };
    let token = session_relay_token(host, options)?;
    let engine = relayed(block_on(Engine::open(dir))?, token.as_ref())?;
    let mut status = through(engine, token, args)?;
    status.setup = found.map(|space| SetUp::Space { space });
    Ok(status)
}

/// The relay token of the session `NXS_SESSION` names, when it is signed in to manufakt.io and its
/// relay is its stage's; `None` for any other relay, which gets no token (RFC 0011, "Reaching
/// manufakt.io's relay"). A session that is not running gets none here, and its open fails.
fn session_relay_token(
    host: Arc<dyn Host>,
    options: Options,
) -> Result<Option<Arc<RelayToken>>, CliError> {
    let Some((session, files, stage)) = session_stage(&host, &options)? else {
        return Ok(None);
    };
    let sign_in = SessionSignIn::in_folder(&files.folder);
    Ok(Some(RelayToken::session(
        host, stage, sign_in, options, session,
    )))
}

/// The session `NXS_SESSION` names, its files, and the stage it signed in to, when it syncs
/// through that stage's relay; `None` for a session that is signed in to none or syncs through
/// another relay, such as a team's own.
pub(crate) fn session_stage(
    host: &Arc<dyn Host>,
    options: &Options,
) -> Result<Option<(SessionId, SessionFiles, Stage)>, CliError> {
    let id = std::env::var(NXS_SESSION).unwrap_or_default();
    let Ok(session) = id.parse::<SessionId>() else {
        return Ok(None);
    };
    let files = SessionFiles::of(&options.data, &session);
    let settings = DeviceSettings::read_file(&files.settings).map_err(Error::from)?;
    let (Some(manufaktio), Some(relay)) = (settings.manufaktio, settings.relay) else {
        return Ok(None);
    };
    let Some(stage) = host.stage(&manufaktio.stage) else {
        return Ok(None);
    };
    if relay.as_str() != stage.relay {
        return Ok(None);
    }
    Ok(Some((session, files, stage)))
}

/// `url` as a relay's URL, or a validation error.
fn relay_url(url: &str) -> Result<RelayUrl, CliError> {
    url.parse()
        .map_err(|e: nexus_flow_facade::NotARelayUrl| CliError {
            kind: Kind::Validation,
            msg: e.to_string(),
        })
}

/// Waits on `engine` until nothing is behind or unconfirmed, or keeps it syncing with `--watch`.
fn wait(mut engine: Engine, args: SyncArgs) -> Result<Status, CliError> {
    if args.watch {
        return Err(watch(&mut engine).into());
    }
    let timeout = args.timeout.map(Duration::from_secs);
    Ok(block_on(engine.sync(timeout))?.into())
}

/// Keeps `engine` open and syncing until the process is stopped; returns only an error.
fn watch(engine: &mut Engine) -> Error {
    loop {
        match block_on(engine.sync(Some(WATCH_STEP))) {
            Ok(_) => thread::sleep(WATCH_STEP),
            Err(Error::Sync(SyncError::TimedOut(_))) => {}
            Err(e) => return e,
        }
    }
}

impl From<SyncStatus> for Status {
    fn from(status: SyncStatus) -> Self {
        Status {
            member: status.member,
            relay: status.relay.map(|r| r.to_string()),
            sign_in: status.sign_in.map(|s| s.as_str()),
            signed_in_until: status.signed_in_until.map(rfc3339),
            admission: status.admission.map(AdmissionOutput::from),
            unconfirmed: status.unconfirmed,
            synced_at: status.synced_at.map(rfc3339),
            refused: status
                .refused
                .into_iter()
                .map(|r| Refused {
                    reason: r.reason(),
                    space: r.space.to_string(),
                    code: r.code,
                    changes: r.changes,
                })
                .collect(),
            not_added: status
                .not_added
                .into_iter()
                .map(|s| NotAdded::new(s.space.to_string(), s.kind))
                .collect(),
            coordination_file_stale: status
                .coordination_file_stale
                .map(CoordinationFileStale::from),
            genesis: status
                .genesis
                .as_ref()
                .map(|step| step.as_ref().ok().map(genesis_copy::Report::from)),
            warning: match &status.genesis {
                Some(Err(e)) => Some(format!("GENESIS was not written into the space: {e}")),
                _ => None,
            },
            setup: None,
        }
    }
}

impl Render for Status {
    fn markdown(&self) -> String {
        let member = match &self.member {
            Some(member) => format!("member `{member}`"),
            None => "no member yet: the database holds none of the repository's spaces".to_owned(),
        };
        let relay = match &self.relay {
            Some(relay) => format!("relay `{relay}`"),
            None => "no relay: island mode".to_owned(),
        };
        let sign_in = self.sign_in.map(|state| match state {
            "required" => "the sign-in to manufakt.io is gone: run `nxs sign-in` again".to_owned(),
            _ => "signed in to manufakt.io".to_owned(),
        });
        let until = self
            .signed_in_until
            .as_ref()
            .map(|until| format!("the session's sign-in to manufakt.io ends at {until}"));
        let admission = self
            .admission
            .as_ref()
            .map(|a| format!("manufakt.io's relayApi.admission last {a}"));
        let unconfirmed = format!("{} unconfirmed", self.unconfirmed);
        let synced = match &self.synced_at {
            Some(at) => format!("last synced at {at}"),
            None => "never synced".to_owned(),
        };
        let refused = self.refused.iter().map(|r| {
            format!(
                "space `{}`: the relay refused {}, first with `{}`{}; {} on this device",
                r.space,
                count(r.changes, "change", "changes"),
                r.code,
                r.reason.map(|why| format!(" ({why})")).unwrap_or_default(),
                if r.changes == 1 {
                    "it stays"
                } else {
                    "they stay"
                }
            )
        });
        [member, relay]
            .into_iter()
            .chain(sign_in)
            .chain(until)
            .chain(admission)
            .chain([unconfirmed, synced])
            .chain(refused)
            .chain(
                self.not_added
                    .iter()
                    .map(|n| format!("space `{}` ({}): `{}`; {}", n.space, n.kind, n.code, n.hint)),
            )
            .chain(self.coordination_file_stale.iter().map(|c| {
                format!(
                    "nexus-flow.toml named {} as the coordination, the repository space records `{}`: `{}`; {}",
                    c.file
                        .as_deref()
                        .map(|f| format!("`{f}`"))
                        .unwrap_or_else(|| "none".to_owned()),
                    c.record,
                    c.code,
                    c.hint
                )
            }))
            .map(|line| format!("- {line}\n"))
            .chain(self.genesis.iter().flatten().map(Render::markdown))
            .collect()
    }

    fn pretty(&self, style: &Style) -> String {
        pretty::status(self, style)
    }
}

/// `seconds` since the Unix epoch as an RFC 3339 time in UTC, to the second.
pub(crate) fn rfc3339(seconds: u64) -> String {
    let days = seconds / 86_400;
    let rest = seconds % 86_400;
    let (year, month, day) = civil(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// The proleptic Gregorian date `days` after 1970-01-01 (Howard Hinnant's `civil_from_days`).
fn civil(days: u64) -> (u64, u64, u64) {
    let z = days + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests;
