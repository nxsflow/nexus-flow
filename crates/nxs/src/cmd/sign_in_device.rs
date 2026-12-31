//! `nxs sign-in --device [--stage prod|staging]` and `nxs sign-in --device --wait [--timeout
//! <seconds>]` (RFC 0011, "Signing in with a device code"; NXS-457): a session in a container
//! without a browser signs in to manufakt.io through central-infra's broker with the device
//! authorization grant, as the broker's client `nexus-flow-agent`.
//!
//! `--device` asks for a code, keeps the device code in the session's `sign-in.keys`, and prints
//! the user code and the page where the person confirms it, at once: an agent's tool shows a
//! command's output only when it ends, and the person must see the code while the wait runs. A
//! second `--device` replaces a code that still waits; over a sign-in, it first revokes the old
//! refresh token, best effort, and `previous_revoked` says whether the broker took it (`null`
//! when there was no sign-in to replace), so a replaced grant frees its slot at once.
//!
//! `--device` also draws a new key pair for the sign-in and keeps its private key in `sign-in.key`
//! beside `sign-in.keys` (RFC 0012, "Long-running sessions"; NXS-539). `--wait` polls the token
//! endpoint every `interval` seconds, five seconds slower after each `slow_down`, with a DPoP proof
//! of that key on every poll, so the broker binds the grant's refresh token to the key; it waits
//! until the person confirms, cancels or the code ends, bounded by `--timeout`, and a timeout keeps
//! the code, so a later `--wait` goes on waiting. A key that is missing, unreadable or another
//! than the code's fails with `sign_in_required` before any poll. Once signed in, it keeps the
//! tokens in `sign-in.keys`, asks the backend for the person's account identity, records the stage
//! and `signed_in_until`, 7 days after the confirmation, in the session's `member.toml`, and sets
//! the session's relay to the stage's. A session never creates an account, whatever the backend
//! answers.
//!
//! `nxs sign-out` and `nxs session end` as a session revoke the sign-in's refresh token at the
//! broker (RFC 7009) and remove `sign-in.keys` and `sign-in.key` ([`sign_out`], [`revocation`]); a
//! broker that cannot be reached is no error, and the grant ends on its own.
//!
//! Both run only as a session: a device signs in with `nxs sign-in` through its browser. A
//! session whose `member.toml` names a relay other than the stage's is refused with `conflict`,
//! since a member database syncs through one relay.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use nexus_flow_facade::{
    clear_session_manufaktio, set_session_manufaktio, DeviceSettings, Engine, Error, InitError,
    Options, RelayUrl, SessionFiles, SessionId,
};
use serde::Serialize;

use crate::block_on::block_on;
use crate::cmd::{sign_in, sign_in_grant};
use crate::error::{CliError, Kind};
use crate::manufaktio::broker::{self, BrokerError, Endpoints};
use crate::manufaktio::device_code::{self, Poll};
use crate::manufaktio::dpop::DpopKey;
use crate::manufaktio::session::{seconds, SessionSignIn, SignInFile, IDLE};
use crate::manufaktio::{agents, backend};
use crate::manufaktio::{Host, Stage};
use crate::output::Render;

/// The variable that names the session a command runs as.
const NXS_SESSION: &str = "NXS_SESSION";

/// How long to wait between two polls when the broker says nothing, and how much longer after
/// each `slow_down` (RFC 8628, 3.5).
const INTERVAL: u64 = 5;

/// What an error of the wait tells the person to run: `code` for a new code, after the code
/// ended or its key is lost, and `wait` to go on waiting, after a `--timeout` ran out (NXS-631).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Again<'a> {
    pub(crate) code: &'a str,
    pub(crate) wait: &'a str,
}

/// What `nxs sign-in --device --wait` tells the person to run.
const SIGN_IN_AGAIN: Again<'static> = Again {
    code: "nxs sign-in --device",
    wait: "nxs sign-in --device --wait",
};

/// What `nxs sign-in --device` prints.
#[derive(Debug, Serialize)]
pub struct Waiting {
    stage: String,
    session: String,
    state: &'static str,
    user_code: String,
    verification_uri: String,
    verification_uri_complete: Option<String>,
    /// When the code ends, in RFC 3339 UTC.
    expires_at: String,
    /// Whether the broker took the revocation of the sign-in this code replaces; `null` when it
    /// replaces none.
    previous_revoked: Option<bool>,
    /// Whether the code was asked under pm's grant, so pm, not the person, confirms it.
    #[serde(skip)]
    under_grant: bool,
}

impl Render for Waiting {
    fn markdown(&self) -> String {
        let page = self
            .verification_uri_complete
            .as_deref()
            .unwrap_or(&self.verification_uri);
        let confirms = match self.under_grant {
            true => format!(
                "- hand pm the code `{}`: pm runs `nxs sign-in --confirm {}` before {}",
                self.user_code, self.user_code, self.expires_at
            ),
            false => format!(
                "- the person opens {page} and confirms the code `{}` before {}",
                self.user_code, self.expires_at
            ),
        };
        format!(
            "- session `{}` asks to sign in to manufakt.io's {} stage\n{confirms}\n- then run `nxs sign-in --device --wait`\n",
            self.session, self.stage
        ) + match self.previous_revoked {
            Some(true) => "- the sign-in this code replaces is revoked\n",
            Some(false) => "- the sign-in this code replaces could not be revoked at the broker; it ends on its own\n",
            None => "",
        }
    }
}

/// What `nxs sign-in --device --wait` prints.
#[derive(Debug, Serialize)]
pub struct SignedIn {
    stage: String,
    session: String,
    state: &'static str,
    /// When the sign-in ends unless it is used, in RFC 3339 UTC: 7 days after the confirmation,
    /// which each refresh moves (RFC 0012, "Long-running sessions").
    signed_in_until: String,
    /// The person's account identity as the backend knows it; `null` when it knows none or its
    /// answer could not be read.
    account_identity: Option<String>,
}

impl Render for SignedIn {
    fn markdown(&self) -> String {
        let identity = match &self.account_identity {
            Some(identity) => format!("- account identity `{identity}`\n"),
            None => "- manufakt.io knows no account of the person yet\n".to_owned(),
        };
        format!(
            "- session `{}` signed in to manufakt.io's {} stage until {}\n{identity}",
            self.session, self.stage, self.signed_in_until
        )
    }
}

/// The session a command runs as, and its files in the data directory `options` names.
pub(crate) struct Session {
    pub(crate) id: SessionId,
    pub(crate) files: SessionFiles,
    pub(crate) sign_in: SessionSignIn,
}

impl Waiting {
    /// The code the person confirms.
    pub(crate) fn user_code(&self) -> &str {
        &self.user_code
    }
}

impl SignedIn {
    /// When the sign-in ends unless it is used, in RFC 3339 UTC.
    pub(crate) fn signed_in_until(&self) -> &str {
        &self.signed_in_until
    }
}

/// Runs `nxs sign-in --device` in `dir` as the session `NXS_SESSION` names.
pub fn code(
    dir: &Path,
    host: Arc<dyn Host>,
    options: Options,
    stage: &str,
    pm_grant: Option<&str>,
) -> Result<Waiting, CliError> {
    ask_under(dir, host, options, stage, pm_grant).map(|(waiting, _)| waiting)
}

/// [`code`], with when the code ends, in seconds since the Unix epoch.
pub(crate) fn ask(
    dir: &Path,
    host: Arc<dyn Host>,
    options: Options,
    stage: &str,
) -> Result<(Waiting, u64), CliError> {
    ask_under(dir, host, options, stage, None)
}

/// [`ask`], under pm's grant `pm_grant` when a role session asks (RFC 0011, "Role sessions sign
/// in on pm's grant"): pm, not the person, confirms its code.
fn ask_under(
    dir: &Path,
    host: Arc<dyn Host>,
    options: Options,
    stage: &str,
    pm_grant: Option<&str>,
) -> Result<(Waiting, u64), CliError> {
    let session = session(&options)?;
    let stage = stage_named(host.as_ref(), stage)?;
    one_relay(&session, &stage)?;
    let endpoints = broker::discover(&stage).map_err(broker_error)?;
    let name = session_name(dir, &session.files, host.as_ref());
    let key = DpopKey::generate().map_err(|e| CliError {
        kind: Kind::Io,
        msg: format!("the session's key: {e}"),
    })?;
    let asked = device_code::authorize(&stage, &endpoints, &name, pm_grant).map_err(|e| {
        match (pm_grant, e) {
            (Some(_), BrokerError::Refused(error)) if error == agents::SESSION_LIMIT => {
                sign_in_grant::too_many()
            }
            (Some(_), BrokerError::Refused(error)) => CliError {
                kind: Kind::Forbidden,
                msg: format!("the broker refused a code under this grant ({error}): pm's grant is unknown or ended; ask pm for its current grant (nxs sign-in --grant) and run nxs sign-in --device --grant <id>"),
            },
            (_, e) => broker_error(e),
        }
    })?;
    let previous_revoked =
        revocation(host.as_ref(), &session.sign_in).map(|revocation| revocation.revoke());
    let expires_at = seconds(host.now()) + asked.expires_in;
    let file = SignInFile::Waiting {
        stage: stage.name.clone(),
        device_code: asked.device_code,
        expires_at,
        interval: asked.interval.unwrap_or(INTERVAL),
        dpop_jkt: Some(key.thumbprint()),
        pm_grant: pm_grant.map(str::to_owned),
    };
    session.sign_in.write_with_key(&file, &key).map_err(io)?;
    let waiting = Waiting {
        stage: stage.name,
        session: session.id.to_string(),
        state: "waiting",
        user_code: asked.user_code,
        verification_uri: asked.verification_uri,
        verification_uri_complete: asked.verification_uri_complete,
        expires_at: rfc3339(expires_at),
        previous_revoked,
        under_grant: pm_grant.is_some(),
    };
    Ok((waiting, expires_at))
}

/// Runs `nxs sign-in --device --wait` as the session `NXS_SESSION` names.
pub fn wait(
    host: Arc<dyn Host>,
    options: Options,
    timeout: Option<u64>,
) -> Result<SignedIn, CliError> {
    wait_for(host, options, timeout, SIGN_IN_AGAIN)
}

/// [`wait`], whose errors tell the person to run `again`: `nxs session request-pairing` waits in
/// the same loop and names itself (NXS-631).
pub(crate) fn wait_for(
    host: Arc<dyn Host>,
    options: Options,
    timeout: Option<u64>,
    again: Again<'_>,
) -> Result<SignedIn, CliError> {
    let session = session(&options)?;
    let Some(SignInFile::Waiting {
        stage,
        device_code,
        expires_at,
        interval,
        dpop_jkt,
        pm_grant,
    }) = session.sign_in.read().map_err(io)?
    else {
        return Err(expired("no code waits for this session", again.code));
    };
    let under_grant;
    let again = match &pm_grant {
        Some(grant) if again.code == SIGN_IN_AGAIN.code => {
            under_grant = format!("nxs sign-in --device --grant {grant}");
            Again {
                code: &under_grant,
                wait: again.wait,
            }
        }
        _ => again,
    };
    let key = match &dpop_jkt {
        Some(jkt) => Some(session.sign_in.bound_key(jkt).map_err(|why| CliError {
            kind: Kind::SignInRequired,
            msg: format!("{why}: run {}", again.code),
        })?),
        None => None,
    };
    let stage = stage_named(host.as_ref(), &stage)?;
    one_relay(&session, &stage)?;
    let endpoints = broker::discover(&stage).map_err(broker_error)?;
    let deadline = timeout.map(|t| seconds(host.now()) + t);
    let code = Code {
        device_code: &device_code,
        expires_at,
        interval,
        key: key.as_ref(),
        again,
    };
    let tokens = poll(host.as_ref(), &session, &endpoints, code, deadline)?;
    let now = seconds(host.now());
    let refresh = tokens.refresh_token.clone().unwrap_or_default();
    session
        .sign_in
        .write(&SignInFile::SignedIn {
            stage: stage.name.clone(),
            refresh_token: refresh,
            access_token: tokens.access_token.clone(),
            access_expires_at: now + tokens.expires_in.unwrap_or(300),
            dpop_jkt,
            confirmed_at: Some(now),
            pm_grant,
        })
        .map_err(io)?;
    let account_identity = backend::call(
        &stage,
        &tokens.access_token,
        "relayApi.accountIdentity",
        &[],
    )
    .ok()
    .and_then(|answer| sign_in::known(&answer).ok().flatten());
    let until = now + IDLE;
    let relay: RelayUrl = stage
        .relay
        .parse()
        .map_err(|e: nexus_flow_facade::NotARelayUrl| CliError {
            kind: Kind::Validation,
            msg: e.to_string(),
        })?;
    set_session_manufaktio(&options, &session.id, &stage.name, &relay, until)?;
    Ok(SignedIn {
        stage: stage.name,
        session: session.id.to_string(),
        state: "signed_in",
        signed_in_until: rfc3339(until),
        account_identity,
    })
}

/// Signs the session `NXS_SESSION` names out of manufakt.io: revokes its refresh token where the
/// broker can be reached, removes `sign-in.keys` and the `[manufaktio]` table of its
/// `member.toml`, and gives the stage it was signed in to; `None` when it was signed in to none.
pub fn sign_out(host: &dyn Host, options: &Options) -> Result<Option<String>, CliError> {
    let session = session(options)?;
    let settings = DeviceSettings::read_file(&session.files.settings).map_err(Error::from)?;
    if let Some(revocation) = revocation(host, &session.sign_in) {
        revocation.revoke();
    }
    session.sign_in.remove().map_err(io)?;
    clear_session_manufaktio(options, &session.id)?;
    Ok(settings.manufaktio.map(|m| m.stage))
}

/// The revocation of the session's sign-in, read before `nxs session end` removes its folder;
/// `None` outside a session and for a session that holds no refresh token.
pub fn session_revocation(host: &dyn Host, options: &Options) -> Option<Revocation> {
    let session = session(options).ok()?;
    revocation(host, &session.sign_in)
}

/// A refresh token to revoke at its stage's broker.
pub struct Revocation {
    stage: Stage,
    refresh_token: String,
}

impl Revocation {
    /// Revokes the refresh token as `nexus-flow-agent`, where the broker can be reached; whether
    /// the broker took it.
    pub fn revoke(self) -> bool {
        broker::discover(&self.stage).is_ok_and(|endpoints| {
            broker::revoke_as(&endpoints, device_code::AGENT_CLIENT, &self.refresh_token)
        })
    }
}

fn revocation(host: &dyn Host, sign_in: &SessionSignIn) -> Option<Revocation> {
    match sign_in.read() {
        Ok(Some(SignInFile::SignedIn {
            stage,
            refresh_token,
            ..
        })) => Some(Revocation {
            stage: host.stage(&stage)?,
            refresh_token,
        }),
        _ => None,
    }
}

/// A device code that waits, as `sign-in.keys` holds it, and the key its polls prove.
struct Code<'a> {
    device_code: &'a str,
    expires_at: u64,
    interval: u64,
    /// `None` for a code asked for before sign-ins were bound.
    key: Option<&'a DpopKey>,
    /// What the person runs again.
    again: Again<'a>,
}

/// Polls until the person confirms the code, each poll with a DPoP proof of its key, and gives
/// the tokens. A code the person cancelled, that ended, that the broker refuses for a person who
/// is not a member of manufakt.io, or that it refuses otherwise is removed from the sign-in file,
/// and its error names the command that asks for a new code; a `--timeout` that runs out keeps it,
/// and its error names the command that goes on waiting.
fn poll(
    host: &dyn Host,
    session: &Session,
    endpoints: &Endpoints,
    code: Code<'_>,
    deadline: Option<u64>,
) -> Result<broker::Tokens, CliError> {
    let Code {
        device_code,
        expires_at,
        mut interval,
        key,
        again,
    } = code;
    let gone = |e: CliError| {
        let _ = session.sign_in.remove();
        e
    };
    loop {
        host.sleep(Duration::from_secs(interval));
        let proof = key
            .map(|key| key.proof("POST", &endpoints.token_endpoint, seconds(host.now())))
            .transpose()
            .map_err(|e| CliError {
                kind: Kind::SignInRequired,
                msg: format!("the session's key sign-in.key: {e}: run {}", again.code),
            })?;
        let answer =
            device_code::poll(endpoints, device_code, proof.as_deref(), expires_at, || {
                seconds(host.now())
            });
        match answer.map_err(broker_error)? {
            Poll::Tokens(tokens) => return Ok(tokens),
            Poll::Pending => {}
            Poll::SlowDown => interval += INTERVAL,
            Poll::Denied => {
                return Err(gone(CliError {
                    kind: Kind::SignInDenied,
                    msg: format!("the person cancelled the sign-in on the broker's page: run {} to ask again", again.code),
                }))
            }
            Poll::Expired => return Err(gone(expired("the code ended before the person confirmed it", again.code))),
            Poll::NotAMember => {
                return Err(gone(CliError {
                    kind: Kind::Forbidden,
                    msg: format!("the broker refused the sign-in: the person who confirmed it is not a member of manufakt.io (manufaktio:member): once they are, run {} again", again.code),
                }))
            }
            Poll::Refused => {
                return Err(gone(CliError {
                    kind: Kind::Forbidden,
                    msg: format!("the broker refused the code: run {} to ask again", again.code),
                }))
            }
        }
        let now = seconds(host.now());
        if now >= expires_at {
            return Err(gone(expired(
                "the code ended before the person confirmed it",
                again.code,
            )));
        }
        if deadline.is_some_and(|d| now >= d) {
            return Err(CliError {
                kind: Kind::Timeout,
                msg: format!(
                    "the person has not confirmed the code yet; it waits until {}: run {} again",
                    rfc3339(expires_at),
                    again.wait
                ),
            });
        }
    }
}

/// The session `NXS_SESSION` names, running, in the data directory `options` names; outside a
/// session, `validation`.
pub(crate) fn session(options: &Options) -> Result<Session, CliError> {
    let id = std::env::var(NXS_SESSION).ok().filter(|v| !v.is_empty());
    let Some(id) = id else {
        return Err(CliError {
            kind: Kind::Validation,
            msg: "nxs sign-in --device signs in an agent session, and NXS_SESSION is not set: a device signs in with nxs sign-in through its browser".to_owned(),
        });
    };
    let id: SessionId = id
        .parse()
        .map_err(|e: nexus_flow_facade::NotASessionId| CliError {
            kind: Kind::Validation,
            msg: format!("{NXS_SESSION}: {e}"),
        })?;
    let files = SessionFiles::of(&options.data, &id);
    if !files.running() {
        return Err(Error::Open(InitError::NoSession {
            session: id,
            folder: files.folder,
        })
        .into());
    }
    let sign_in = SessionSignIn::in_folder(&files.folder);
    Ok(Session { id, files, sign_in })
}

/// Refuses a session whose `member.toml` names a relay other than `stage`'s.
fn one_relay(session: &Session, stage: &Stage) -> Result<(), CliError> {
    let settings = DeviceSettings::read_file(&session.files.settings).map_err(Error::from)?;
    match settings.relay {
        Some(relay) if relay.as_str() != stage.relay => Err(CliError {
            kind: Kind::Conflict,
            msg: format!(
                "this session syncs through {relay}, and a member database syncs through one relay: manufakt.io's {} stage syncs through {}",
                stage.name, stage.relay
            ),
        }),
        _ => Ok(()),
    }
}

/// The name the device code request sends for the session of `files`, which the broker's page
/// and manufakt.io's session page show (RFC 0011; RFC 0012, "The session's link").
pub(crate) fn session_name(dir: &Path, files: &SessionFiles, host: &dyn Host) -> String {
    let (role, ticket) = role_of(dir, files);
    device_code::session_name(role.as_deref(), ticket.as_deref(), &host.host_name())
}

/// The role and ticket of the session's role record, for its name on the broker's page; pm's
/// session, which has no record before it is paired, is `pm`, and a session with neither names
/// no role.
fn role_of(dir: &Path, files: &SessionFiles) -> (Option<String>, Option<String>) {
    let record = block_on(Engine::open(dir))
        .ok()
        .and_then(|engine| block_on(engine.session_role()).ok().flatten());
    match record {
        Some(record) => (Some(record.role), record.ticket_key),
        None if files.is_agent() => (Some("pm".to_owned()), None),
        None => (None, None),
    }
}

fn stage_named(host: &dyn Host, name: &str) -> Result<Stage, CliError> {
    host.stage(name).ok_or_else(|| CliError {
        kind: Kind::Validation,
        msg: format!("{name:?} is not a stage of manufakt.io: use prod or staging"),
    })
}

fn expired(why: &str, again: &str) -> CliError {
    CliError {
        kind: Kind::SignInExpired,
        msg: format!("{why}: run {again} again"),
    }
}

fn broker_error(e: BrokerError) -> CliError {
    CliError {
        kind: Kind::Io,
        msg: e.to_string(),
    }
}

fn io(e: std::io::Error) -> CliError {
    CliError {
        kind: Kind::Io,
        msg: format!("the session's sign-in file: {e}"),
    }
}

/// `seconds` since the Unix epoch as RFC 3339 UTC, to the second.
fn rfc3339(seconds: u64) -> String {
    crate::cmd::sync::rfc3339(seconds)
}
