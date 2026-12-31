//! `nxs session request-pairing` on manufakt.io's page (RFC 0012, "A cloud session starts a
//! project"; RFC 0011's lines "On manufakt.io's page"; NXS-606).
//!
//! The command prints the link the person opens at once, in an `open` line. The link names the
//! checkout's origin, the space `nexus-flow.toml` names, the role `pm`, the session's name and
//! member id, and a key drawn for this run (see [`link`](super::link)). A session that holds no
//! sign-in yet first asks for a device code at the stage `--stage` names, else the one
//! `nexus-flow.toml` names, else `prod`, as `nxs sign-in --device` does. The link and the `open` line carry its `user_code`, which the page
//! confirms on the person's click, and a `signed_in` line follows once it is confirmed. A code that
//! ends without a sign-in (it lapses, the person cancels it, or the broker refuses a person who is
//! not a member of manufakt.io), a `--timeout` that runs out while it waits, and a key file that is
//! lost fail as `nxs sign-in --device --wait` does, and say to run `nxs session request-pairing`
//! again, with the `--stage` given (NXS-631).
//!
//! The session asks manufakt.io's backend with its bearer, every [`POLL`], for the account the
//! page signed under that key (`sessionAccountApi.take({ id })`, `{ identity, sig }` or 404). It
//! ignores an answer whose `sig` does not hold. The backend's own `relayApi.accountIdentity`
//! chooses nothing:
//!
//! - **Without `[sync] account`** in `nexus-flow.toml`, the session waits for the signed account
//!   and posts its request to that account alone (NoCentralDB 0.7's challenge and answer). It
//!   prints `waiting` with the account, `challenged` with its two words at the positions the page
//!   drew, and `paired` with the member and the spaces the page added it to, once they reached it
//!   through the relay and no new one followed for [`SETTLED`]; when none reached it in time,
//!   `spaces` is empty and `next` says the next `nxs sync` brings them. No `confirm` line follows. No
//!   signed account before `--timeout`, the device code's end or [`WAIT`] is `timeout`, with
//!   nothing posted.
//! - **With `[sync] account`**, the backend must name that account, as on RFC 0011's way. The
//!   request goes to it at once, so a terminal can still accept it, and the session watches for
//!   the signed account meanwhile ([`follow`](super::follow)).
//!
//! On both ways, a relay that holds no pairing mailbox for the account yet, because the device
//! the page signed in on has not reached it, is asked again until the run ends, with a
//! `mailbox_awaited` line at the first refusal; a mailbox that never comes is the relay's
//! `not_found`, as before.
//!
//! A checkout without an origin on a forge is `validation` before any link. A checkout without a
//! `nexus-flow.toml` holds the session on no space: the link names no `space`, since the page
//! creates or picks it.

use std::io::Write;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

use nexus_flow_facade::{
    DeviceSettings, Engine, Error, Options, PairingRequested, SessionError, SessionFiles,
    SessionId, SpaceId,
};
use serde::Serialize;
use serde_json::{json, Value};

use super::follow::{follow, Watch};
use super::left_open::LeftOpen;
use super::link::{on_a_forge, Key, Link};
use super::{account_identity, signed_in, write};
use crate::block_on::block_on;
use crate::cmd::sign_in_device;
use crate::cmd::sync::{rfc3339, session_engine_in};
use crate::error::{CliError, Kind};
use crate::interrupt::{self, Held};
use crate::manufaktio::backend::BackendError;
use crate::manufaktio::session::seconds;
use crate::manufaktio::session_tokens::SessionSigned;
use crate::manufaktio::tokens::{Bearer, CallError};
use crate::manufaktio::Host;

/// How long the session waits for the signed identity when `--timeout` says nothing: as long as
/// manufakt.io's backend keeps it (RFC 0012, "The account, signed for the session").
const WAIT: Duration = Duration::from_secs(15 * 60);

/// How long the session waits between two questions to the backend.
pub(super) const POLL: Duration = Duration::from_secs(2);

/// One line of `nxs session request-pairing` on the page, with its keys in the order RFC 0011
/// lists them.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(super) enum Line {
    Open {
        session: String,
        state: &'static str,
        pair_url: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        user_code: Option<String>,
        until: String,
    },
    SignedIn {
        session: String,
        state: &'static str,
        signed_in_until: String,
    },
    Waiting {
        session: String,
        state: &'static str,
        account_identity: String,
        until: String,
    },
    Challenged {
        session: String,
        state: &'static str,
        positions: [usize; 2],
        words: [String; 2],
    },
    MailboxAwaited {
        session: String,
        state: &'static str,
        account_identity: String,
        until: String,
        next: &'static str,
    },
    Paired {
        session: String,
        state: &'static str,
        member: String,
        spaces: Vec<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        next: Option<&'static str>,
    },
}

/// What `mailbox_awaited` says while the relay holds no pairing mailbox for the account yet.
const MAILBOX_NEXT: &str = "the relay holds no pairing mailbox for the account yet: the session asks again until the browser's device of the account reaches the relay, or until the request lapses";

/// The first and the longest wait between two posts to a mailbox the relay does not hold yet.
const BACKOFF: (Duration, Duration) = (Duration::from_millis(250), POLL);

/// What `paired` says when no space the page added the session to has reached it in time.
const SPACES_NEXT: &str = "no space has reached this session yet: the spaces the page added it to arrive with the next nxs sync, which also writes nexus-flow.toml";

/// How long no new space may arrive before the session counts the spaces the page added it to as
/// all there (RFC 0012, "The order of the setup", until NoCentralDB says so, NOC-1023).
const SETTLED: Duration = Duration::from_secs(2);

/// How long the session waits between two looks at the spaces it holds.
const LOOK: Duration = Duration::from_millis(200);

/// Runs the page's way in `dir` as pm's session `id`, whose files are `files`, writing its lines to `out` as they
/// come.
pub fn run(
    dir: &Path,
    host: Arc<dyn Host>,
    options: Options,
    (id, files): (&SessionId, &SessionFiles),
    (committed, given): (Option<String>, Option<crate::manufaktio::Stage>),
    timeout: Option<u64>,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let origin = nexus_flow_facade::checkout_origin(dir)
        .filter(on_a_forge)
        .ok_or_else(|| CliError {
            kind: Kind::Validation,
            msg: "a project started from a session needs a remote named origin on a forge, such as github.com: add it with git remote add origin <url>, then ask again".to_owned(),
        })?;
    let session = id.to_string();
    let space = nexus_flow_facade::repository_space(dir)?;
    // A checkout whose `nexus-flow.toml` names no space yet holds the session on no space.
    let checkout = space.is_some().then_some(dir);
    let member = match checkout {
        Some(dir) => block_on(Engine::open(dir))?,
        None => block_on(Engine::open_member())?,
    }
    .member_id();
    let name = sign_in_device::session_name(dir, files, host.as_ref());
    let key = Key::draw().map_err(|e| CliError {
        kind: Kind::Io,
        msg: format!("the link's key: {e}"),
    })?;
    let again = match &given {
        Some(stage) => format!("nxs session request-pairing --stage {}", stage.name),
        None => "nxs session request-pairing".to_owned(),
    };
    let began = host.now();
    let mut until = began + timeout.map_or(WAIT, |t| Duration::from_secs(t).min(WAIT));
    let asked = if holds_sign_in(files)? {
        None
    } else {
        let stage = match given {
            Some(stage) => stage,
            None => stage_of(&host, dir)?,
        };
        let (waiting, ends) =
            sign_in_device::ask(dir, Arc::clone(&host), options.clone(), &stage.name)?;
        until = until.min(SystemTime::UNIX_EPOCH + Duration::from_secs(ends));
        Some((waiting, stage))
    };
    let code = asked.as_ref().map(|(waiting, _)| waiting.user_code());
    let connect = match &asked {
        Some((_, stage)) => stage.connect.clone(),
        None => signed_in(&host, files)?.stage().connect.clone(),
    };
    let link = Link {
        connect: &connect,
        code,
        member: &member,
        origin: &origin,
        space: space.as_deref(),
        session_name: &name,
        key: &key,
    };
    write(
        out,
        &Line::Open {
            session: session.clone(),
            state: "open",
            pair_url: link.url(),
            user_code: code.map(str::to_owned),
            until: rfc3339(seconds(until)),
        },
    );
    if asked.is_some() {
        let left = until.duration_since(host.now()).unwrap_or_default();
        let signed_in = sign_in_device::wait_for(
            Arc::clone(&host),
            options.clone(),
            Some(left.as_secs()),
            sign_in_device::Again {
                code: &again,
                wait: &again,
            },
        )?;
        write(
            out,
            &Line::SignedIn {
                session: session.clone(),
                state: "signed_in",
                signed_in_until: signed_in.signed_in_until().to_owned(),
            },
        );
    }
    let signed = signed_in(&host, files)?;
    let signed = Signed {
        bearer: &signed,
        key: &key,
        member: &member,
        code,
    };
    let remaining = |host: &dyn Host| {
        timeout.map(|t| {
            let spent = host.now().duration_since(began).unwrap_or_default();
            Duration::from_secs(t).saturating_sub(spent)
        })
    };
    let Some(identity) = committed else {
        let identity = signed_account(host.as_ref(), &signed, until)?;
        let mut engine = session_engine_in(checkout, &host, Some(&options))?;
        let left_open = LeftOpen::of(&files.folder);
        let held = interrupt::hold();
        let member = posted(
            &engine,
            (&session, &identity),
            || remaining(host.as_ref()),
            (left(host.as_ref(), until), until),
            (&held, &mut *out),
        )
        .and_then(|requested| {
            let followed = block_on(follow(
                &engine,
                requested,
                (&session, &identity),
                (None, &held, &left_open),
                &mut *out,
            ));
            left_open.close();
            followed
        });
        drop(held);
        let member = member?;
        return paired(
            &mut engine,
            member,
            &session,
            left(host.as_ref(), until),
            out,
        );
    };
    if account_identity(&host, files)? != identity {
        return Err(CliError {
            kind: Kind::Forbidden,
            msg: "you signed in on manufakt.io with another account than the one this project uses ([sync] account in nexus-flow.toml), so this session asked nothing: it joins only the project's account. It keeps that sign-in, so run nxs sign-out, then nxs session request-pairing again, and on manufakt.io's page choose \"Sign in with another account\" and sign in with the project's account before you confirm".to_owned(),
        });
    }
    let mut engine = session_engine_in(checkout, &host, Some(&options))?;
    let watch = Watch::default();
    let left_open = LeftOpen::of(&files.folder);
    let held = interrupt::hold();
    let member = std::thread::scope(|scope| {
        scope.spawn(|| watch.run(host.as_ref(), &signed, until));
        let followed = posted(
            &engine,
            (&session, &identity),
            || remaining(host.as_ref()),
            (left(host.as_ref(), until), until),
            (&held, &mut *out),
        )
        .and_then(|requested| {
            let followed = block_on(follow(
                &engine,
                requested,
                (&session, &identity),
                (Some(&watch), &held, &left_open),
                &mut *out,
            ));
            left_open.close();
            followed
        });
        watch.stop();
        followed
    });
    drop(held);
    let member = member?;
    paired(
        &mut engine,
        member,
        &session,
        left(host.as_ref(), until),
        out,
    )
}

/// Posts the session's request to the account `identity`'s mailbox. A relay that holds no
/// mailbox for the account yet, because the device the page signed in on has not reached it, is
/// asked again, with a backoff of [`BACKOFF`], for at most `left`, the time left until `until`:
/// the first refusal prints `mailbox_awaited`, and one that lasts the whole run is the relay's
/// `not_found`. Any other refusal ends the run at once, and so does a signal `held` takes between
/// two posts, with nothing posted.
fn posted<'e>(
    engine: &'e Engine,
    (session, identity): (&str, &str),
    remaining: impl Fn() -> Option<Duration>,
    (left, until): (Duration, SystemTime),
    (held, out): (&Held, &mut dyn Write),
) -> Result<PairingRequested<'e>, CliError> {
    let deadline = Instant::now() + left;
    let mut backoff = BACKOFF.0;
    let mut said = false;
    loop {
        match block_on(engine.request_pairing(identity, remaining())) {
            Err(Error::Pairing(SessionError::NoMailbox)) if held.asked_now() => {
                return Err(CliError {
                    kind: Kind::PairingExpired,
                    msg: "stopped by a signal before the relay took this session's pairing request: nothing is left open, and nxs session request-pairing can ask again at once".to_owned(),
                });
            }
            Err(Error::Pairing(SessionError::NoMailbox)) if Instant::now() < deadline => {
                if !said {
                    said = true;
                    write(
                        out,
                        &Line::MailboxAwaited {
                            session: session.to_owned(),
                            state: "mailbox_awaited",
                            account_identity: identity.to_owned(),
                            until: rfc3339(seconds(until)),
                            next: MAILBOX_NEXT,
                        },
                    );
                }
                std::thread::sleep(backoff.min(deadline.saturating_duration_since(Instant::now())));
                backoff = (backoff * 2).min(BACKOFF.1);
            }
            requested => return requested.map_err(CliError::from),
        }
    }
}

/// How long is left of the run until `until`, by `host`'s clock.
fn left(host: &dyn Host, until: SystemTime) -> Duration {
    until.duration_since(host.now()).unwrap_or_default()
}

/// Prints `paired` for the session's `member` once it was paired on the page: with the spaces the
/// page added it to, which reach it through the relay after the answer. It syncs until it holds
/// at least one and no new one has arrived for [`SETTLED`], for at most `left`. A session that
/// holds none by then is paired all the same: `spaces` is empty, and `next` says that they arrive
/// with the next `nxs sync`.
fn paired(
    engine: &mut Engine,
    member: Option<String>,
    session: &str,
    left: Duration,
    out: &mut dyn Write,
) -> Result<(), CliError> {
    let Some(member) = member else {
        return Ok(());
    };
    let spaces = joined(engine, left)?;
    let next = spaces.is_empty().then_some(SPACES_NEXT);
    super::write(
        out,
        &Line::Paired {
            session: session.to_owned(),
            state: "paired",
            member,
            spaces: spaces.iter().map(ToString::to_string).collect(),
            next,
        },
    );
    Ok(())
}

/// The spaces `engine` holds once at least one has arrived and none has followed for
/// [`SETTLED`], or what it holds when `left` has passed.
fn joined(engine: &mut Engine, left: Duration) -> Result<Vec<SpaceId>, CliError> {
    let deadline = Instant::now() + left;
    let mut held: Vec<SpaceId> = Vec::new();
    let mut since = Instant::now();
    loop {
        let step = LOOK.min(deadline.saturating_duration_since(Instant::now()));
        // A space still behind only means the wait goes on.
        let _ = block_on(engine.all_caught_up(Some(step)));
        let spaces = block_on(engine.spaces()).map_err(CliError::from)?;
        if spaces.iter().any(|space| !held.contains(space)) {
            held = spaces;
            since = Instant::now();
        }
        let now = Instant::now();
        if (!held.is_empty() && now.duration_since(since) >= SETTLED) || now >= deadline {
            return Ok(held);
        }
        std::thread::sleep(LOOK.min(deadline.saturating_duration_since(now)));
    }
}

/// What the session asks manufakt.io's backend for the account the page signed: with its
/// `bearer`, under the link's `key`, for its `member` and device `code`.
pub(super) struct Signed<'a> {
    pub bearer: &'a SessionSigned,
    pub key: &'a Key,
    pub member: &'a str,
    pub code: Option<&'a str>,
}

/// Asks the backend once for the account the page signed: `Some` when it holds, `None` while
/// nothing that holds is stored, or the backend cannot be reached for a while.
pub(super) fn asked(signed: &Signed<'_>) -> Result<Option<String>, CliError> {
    let args = [json!({ "id": signed.key.id() })];
    match signed.bearer.call("sessionAccountApi.take", &args) {
        Ok(answer) => Ok(holding(&answer, signed)),
        Err(CallError::Backend(BackendError::Status(404, _)))
        | Err(CallError::Backend(BackendError::Unreachable(_))) => Ok(None),
        Err(CallError::Backend(BackendError::Status(status, _))) if status >= 500 => Ok(None),
        Err(CallError::SignInRequired(why)) => Err(CliError {
            kind: Kind::SignInRequired,
            msg: format!("{why}: run nxs sign-in --device, then ask again"),
        }),
        Err(e) => Err(CliError {
            kind: Kind::Io,
            msg: format!(
                "manufakt.io's backend did not hand over the account the page signed: {e}"
            ),
        }),
    }
}

/// The account the page signed for the session, from manufakt.io's backend: asked every
/// [`POLL`] until `until`, then `timeout`.
fn signed_account(
    host: &dyn Host,
    signed: &Signed<'_>,
    until: SystemTime,
) -> Result<String, CliError> {
    loop {
        if let Some(identity) = asked(signed)? {
            return Ok(identity);
        }
        if host.now() + POLL > until {
            return Err(CliError {
                kind: Kind::Timeout,
                msg: "no account was signed for this session on manufakt.io's page in time: show the person the link again with a new nxs session request-pairing".to_owned(),
            });
        }
        host.sleep(POLL);
    }
}

/// The identity of `answer`, `{ identity, sig }`, when its `sig` holds under the link's key for
/// the session's member and device code.
fn holding(answer: &Value, signed: &Signed<'_>) -> Option<String> {
    let identity = answer["identity"].as_str()?;
    let sig = answer["sig"].as_str()?;
    signed
        .key
        .holds(identity, signed.member, signed.code, sig)
        .then(|| identity.to_owned())
}

/// Whether the session holds a sign-in to manufakt.io, so it asks for no device code.
fn holds_sign_in(files: &SessionFiles) -> Result<bool, CliError> {
    let settings = DeviceSettings::read_file(&files.settings).map_err(Error::from)?;
    Ok(settings.manufaktio.is_some())
}

/// The stage the session asks its device code at: the one `nexus-flow.toml` names, else `prod`,
/// as `nxs sign-in --device` has it.
fn stage_of(host: &Arc<dyn Host>, dir: &Path) -> Result<crate::manufaktio::Stage, CliError> {
    let name = nexus_flow_facade::repository_stage(dir)?.unwrap_or_else(|| "prod".to_owned());
    host.stage(&name).ok_or_else(|| CliError {
        kind: Kind::Validation,
        msg: format!("{name:?} is not a stage of manufakt.io: use prod or staging"),
    })
}
