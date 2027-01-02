//! The setup `nxs sync` runs when nothing is set up (RFC 0012, "The flow, in order"; NXS-536):
//! the device has no relay of its own and no sign-in to manufakt.io. In a terminal it offers the
//! endpoints in a menu driven by the arrow keys ([`super::menu`]; NXS-563), with the stage
//! `nexus-flow.toml` names preselected, or takes the stage `--stage` names, also without a
//! terminal. It opens manufakt.io's connect URL in the system browser at once, shows the URL on
//! `c` or when no browser opens, signs the device in through it ([`sign_in::through_connect`]), records the stage in
//! `nexus-flow.toml` when that names none, and pairs the browser (RFC 0012, "Leg 2: the
//! pairing"): when the device holds the person's account, it syncs once so the relay serves the
//! account, sends the browser back to the connect page with `join=browser`, and pairs the
//! invitation the page hands to its loopback's `/pair` through the relay. When the person's account
//! is another device's and this device holds none, it opens its database for pairing, sends the
//! page its invitation with `join=nxs`, takes the account to join from the page's device, and only
//! when the backend names the same, waits for that account's answer through the relay, sends the
//! page on with `step=go`, and writes its own records once paired (NXS-451). When the page is no
//! device of the account either and hands over its own invitation (`join=both`; NXS-573), it keeps
//! that hand-off open, asks the account through its pairing mailbox, with the words a device of the
//! account takes two of in `nxs member requests`, then pairs the browser through the relay and only then answers the page; Ctrl-C, a
//! lapse or a decline of its own pairing answers the page with a failure. A device that holds an
//! account of its own whose spaces nobody else has seen pairs beside it the same way and moves the
//! repository space into the person's account (NXS-538; RFC 0012, "When the device already holds an
//! account"); one whose space holds more stops before leg 2 with `conflict`. The connect URL says
//! which of the two the device is with `own=fresh` or `own=kept`. Once the device is in the
//! person's account, the setup writes that account into `nexus-flow.toml` as `[sync] account` when
//! the file names none and tells the person to commit it; a file that names another account is
//! left as it was, and the setup stops with `conflict` (NXS-588).
//!
//! The menu is shown only where a person reads and types: stdin and stdout are terminals, as `nxs
//! member requests` answers only there (NXS-459). Each step is one line ([`super::lines`]); the
//! move of a space into the account (NXS-538) adds its own line where `rehomed` names one.

use std::future::Future;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::task::Poll;
use std::time::{Duration, Instant};

use nexus_flow_facade::{
    repository_account, repository_space, repository_stage, write_repository_account,
    write_repository_stage, DeviceSettings, Engine, Error, MovedSpace, Options, Own, PairingError,
    RepositoryAccount,
};
use serde::Serialize;

use super::lines::Lines;
use super::menu::{keys, Menu, Step};
use super::merge::{self, Merge, MergedSpace};
use super::space::{self, Space};
use super::stop::Held;
use crate::block_on::block_on;
use crate::cmd::sign_in::{self, SignedIn};
use crate::error::{CliError, Kind};
use crate::manufaktio::connect::{self, Callback, Run};
use crate::manufaktio::{Host, Stage};

/// What the setup adds to `nxs sync`'s output (RFC 0012, "The output").
#[derive(Debug, Serialize)]
pub struct Setup {
    stage: String,
    /// As `nxs sign-in` prints it: `created`, `kept`, `same` or `pair`.
    account: &'static str,
    /// The person's account identity, 64 lowercase hex digits; `null` until the backend knows it.
    account_identity: Option<String>,
    /// Who was paired: `browser`, `nxs`, `both` or `none`.
    joined: &'static str,
    /// How the pairing went: `browser` for the local hand-off, `scan` or `words`.
    way: &'static str,
    /// The spaces created again under the person's account; empty when none.
    rehomed: Vec<serde_json::Value>,
    /// The copies merged into a space the account already held, with what moved; every count 0
    /// for a fresh copy that names the account's space. Empty when none.
    merged: Vec<MergedSpace>,
    /// Whether the setup wrote `[sync] stage` into `nexus-flow.toml`.
    pub stage_written: bool,
    /// The repository space the checkout works in from now on (RFC 0012, "The space, found or
    /// created"); `null` only until the step that finds or creates it ran.
    pub space: Option<Space>,
}

/// Whether nothing is set up for sync on the device `options` names: no relay of its own and no
/// sign-in to manufakt.io.
pub fn needed(options: &Options) -> Result<bool, CliError> {
    let settings = DeviceSettings::read(&options.data).map_err(Error::from)?;
    Ok(settings.relay.is_none() && settings.manufaktio.is_none())
}

/// Sets up sync for the repository at or above `dir`, on the device `options` names: through the
/// menu, whose keys come from `stdin`, or for `given`, and through the connect page, telling each
/// step on `lines`. `None` when the person cancelled in the menu, with nothing written.
pub fn run(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: &Options,
    given: Option<&str>,
    stdin: &mut dyn Read,
    lines: &mut Lines<'_>,
) -> Result<Option<Setup>, CliError> {
    if !lines.live() && given.is_none() {
        return Err(CliError {
            kind: Kind::Validation,
            msg: "this device has no sync set up yet: run nxs sync in a terminal to set it up through manufakt.io, pass --stage <stage>, or run nxs sync --relay <url> for a relay without sign-in".to_owned(),
        });
    }
    let named = repository_stage(dir).ok().flatten();
    let stage = match given {
        Some(_) => sign_in::chosen(dir, host, given)?,
        None => match menu(host, named.as_deref(), stdin, lines)? {
            Some(stage) => stage,
            None => return Ok(None),
        },
    };
    if let Some(named) = named.as_deref().filter(|named| *named != stage.name) {
        return Err(other_stage(&stage.name, named));
    }
    lines.done(&format!("Sync through {}", Menu::endpoint(&stage.name)));
    let own = block_on(Engine::device_own_with(dir, options.clone()))?;
    // Only a space this device holds moves into the person's account: a committed id of a space
    // it never held, as after `nxs init` in a clone of the project, is kept (NXS-670).
    let holds_named = block_on(Engine::device_holds_named_space_with(dir, options.clone()))?;
    // A copy that may merge into a space of the person's account pairs first and is merged then,
    // instead of stopping before leg 2 (RFC 0012, "The order of the setup").
    let may_merge = block_on(Engine::device_may_merge_with(dir, options.clone()))?.is_some();
    let (signed_in, callback, run) = sign_in_with(
        host,
        options,
        stage.clone(),
        own,
        "Waiting for you in the browser (Ctrl-C cancels)",
        stdin,
        lines,
    )?;
    lines.done(&signed(&signed_in, "Signed in"));
    if names_another_account(dir, options, &signed_in)? {
        callback.page("Setting up sync did not finish. You can close this tab.");
        return Err(other_account(match signed_in.account_identity {
            Some(_) => Other::SignedIn,
            None => Other::DeviceIn,
        }));
    }
    // A checkout whose `nexus-flow.toml` names no space gets the stage once its space is found or
    // created at the end of the setup (RFC 0012, "The space, found or created").
    let mut found = None;
    let mut stage_written = match repository_space(dir)? {
        Some(_) => write_repository_stage(dir, &signed_in.stage)?,
        None => false,
    };
    let mut rehomed = Vec::new();
    let mut merged = Vec::new();
    let mut cancelled = false;
    let (joined, identity, way) = match (signed_in.account, &signed_in.account_identity) {
        ("pair", _) if signed_in.left_behind && !may_merge && !still_fresh(dir, options, own)? => {
            callback.page("Setting up sync did not finish. You can close this tab.");
            return Err(CliError {
                kind: Kind::Conflict,
                msg: "your manufakt.io account is another device's, and this device holds an account of its own with a space someone else may have seen or that holds more than nxs init wrote, so nxs did not move it: run nxs device join --request --leave-account to pair beside it, which leaves that account on this device untouched".to_owned(),
            });
        }
        ("pair", Some(identity)) => {
            lines.wait("Waiting for your browser to add this machine to your account");
            let joining = Joins {
                beside: signed_in.left_behind,
                holds_named,
                moved: &mut rehomed,
                merge: may_merge,
                fresh: own == Own::Fresh,
                merged: &mut merged,
                cancelled: &mut cancelled,
            };
            let leg = Leg {
                dir,
                host,
                options,
                stage: &stage,
                run: &run,
            };
            nxs_joins(&leg, callback, identity.clone(), joining, stdin, lines)?
        }
        _ => {
            // This device holds the person's account, so it finds or creates the checkout's space
            // before the browser joins: a new account holds nothing yet that the relay could serve
            // the browser's wait from, and the browser is added to the space when it pairs (RFC
            // 0012, "The space, found or created").
            if repository_space(dir)?.is_some() {
                let created = signed_in.account == "created";
                if let Err(e) = holds_the_named_space(dir, host, options, lines, created) {
                    callback.page("Setting up sync did not finish. You can close this tab.");
                    return Err(e);
                }
            } else {
                match space::find_or_create(dir, host, options, stdin, lines) {
                    Ok(Some((space, written))) => {
                        found = Some(space);
                        stage_written |= written;
                    }
                    Ok(None) => {
                        callback.page("Setting up sync did not finish. You can close this tab.");
                        return Ok(None);
                    }
                    Err(e) => {
                        callback.page("Setting up sync did not finish. You can close this tab.");
                        return Err(e);
                    }
                }
            }
            lines.wait("Waiting for your browser to join your account");
            let (joined, identity) = browser_joins(dir, host, options, &stage, callback, &run)?;
            lines.done("Your browser is a device of your account");
            (joined, identity, "browser")
        }
    };
    if cancelled {
        return Ok(None);
    }
    // The spaces moved into the person's account (NXS-538), each with a line of its own.
    for space in &rehomed {
        lines.done(&format!("Space {} moved into your account", space.name));
    }
    if !rehomed.is_empty() {
        lines.note("nexus-flow.toml names the new space id: commit it");
    }
    // A checkout whose `nexus-flow.toml` names no space gets the account once its space is found
    // or created, right after the setup (RFC 0012, "The space, found or created").
    if repository_space(dir)?.is_some() {
        match block_on(write_repository_account(dir, options.clone()))? {
            RepositoryAccount::Written => {
                lines.note("nexus-flow.toml names your account: commit it")
            }
            RepositoryAccount::Other => return Err(other_account(Other::DeviceIn)),
            RepositoryAccount::Same | RepositoryAccount::NoAccount => {}
        }
    }
    let space = match (merged.first(), rehomed.first()) {
        (Some(merged), _) => Some(Space {
            id: merged.into.clone(),
            how: "merged",
        }),
        (None, Some(moved)) => Some(Space {
            id: moved.new.clone(),
            how: "moved",
        }),
        (None, None) if found.is_some() => found,
        (None, None) => repository_space(dir)?.map(|id| Space { id, how: "named" }),
    };
    let rehomed = rehomed
        .iter()
        .map(|space| serde_json::json!({ "old": space.old, "new": space.new }))
        .collect();
    Ok(Some(Setup {
        stage: signed_in.stage,
        account: signed_in.account,
        account_identity: Some(identity),
        joined,
        way,
        rehomed,
        merged,
        stage_written,
        space,
    }))
}

/// Whether `nexus-flow.toml` names another account than the person's, asked before the setup
/// writes anything into it, so that the file stays as it was (NXS-588): the person's account is
/// the one the backend names, or else the one the device holds when it keeps its own. Only a
/// hint: what the setup writes at the end is the account the device is in once paired.
fn names_another_account(
    dir: &Path,
    options: &Options,
    signed_in: &SignedIn,
) -> Result<bool, CliError> {
    if repository_space(dir)?.is_none() {
        return Ok(false);
    }
    let Some(named) = repository_account(dir)? else {
        return Ok(false);
    };
    let person = match (&signed_in.account_identity, signed_in.account) {
        (Some(identity), _) => Some(identity.clone()),
        (None, "pair") => None,
        (None, _) => block_on(Engine::device_account_with(options.clone()))?,
    };
    Ok(person.is_some_and(|person| person != named))
}

/// Where the setup found that `nexus-flow.toml` names another account than the person's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Other {
    /// The sign-in named it, before the device joined any account: signing out and in again with
    /// the project's account sets the device up in it (NXS-696).
    SignedIn,
    /// The device is in it: signing out leaves the device's database and account as they are
    /// (`nxs sign-out`), so the text promises no way into the project's account.
    DeviceIn,
}

/// The refusal when `nexus-flow.toml` names another account than the person's, which nxs never
/// overwrites (NXS-588). In a project a teammate set up under their own account, the file rightly
/// names theirs, so the text does not read as a mistake (NXS-696).
pub(super) fn other_account(other: Other) -> CliError {
    let msg = match other {
        Other::SignedIn => "you signed in with another manufakt.io account than the one this project uses ([sync] account in nexus-flow.toml), so nxs paired nothing and left the file as it was. To use the project's account here, run nxs sign-out, then nxs sync, and on manufakt.io's page choose \"Sign in with another account\" and sign in with it. In a project a teammate set up under their own account, the file rightly names theirs",
        Other::DeviceIn => "this device is in another manufakt.io account than the one this project uses ([sync] account in nexus-flow.toml), so nxs left the file as it was: agent sessions of this repository join the project's account. In a project a teammate set up under their own account, that is how it should be. If the file should name this device's account instead, replace [sync] account with what nxs account identity prints, and commit the file",
    };
    CliError {
        kind: Kind::Conflict,
        msg: msg.to_owned(),
    }
}

/// The line of a sign-in that is `done`, with the name it gives for the person when it gives one.
fn signed(signed_in: &SignedIn, done: &str) -> String {
    match &signed_in.name {
        Some(name) => format!("{done} as {name}"),
        None => format!("{done} to manufakt.io"),
    }
}

/// Leg 2 when this device holds the person's account (`created`, `kept`, `same`): syncs once so
/// the relay serves the account, sends the browser back to the connect page with `join=browser`,
/// and pairs the invitation the page hands over on the loopback through the relay. Gives who
/// joined and the account's identity.
fn browser_joins(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: &Options,
    stage: &Stage,
    callback: Callback,
    run: &Run,
) -> Result<(&'static str, String), CliError> {
    let failed = |callback: Callback, e: CliError| {
        callback.page("Setting up sync did not finish. You can close this tab.");
        e
    };
    let identity = match block_on(Engine::device_account_with(options.clone())) {
        Ok(Some(identity)) => identity,
        Ok(None) => {
            return Err(failed(
                callback,
                CliError {
                    kind: Kind::Io,
                    msg: "this device holds no account to pair the browser into".to_owned(),
                },
            ))
        }
        Err(e) => return Err(failed(callback, e.into())),
    };
    let (mut engine, token) = match super::engine_for(dir, host, options.clone()) {
        Ok(opened) => opened,
        Err(e) => return Err(failed(callback, e)),
    };
    if let Err(e) = block_on(engine.sync(Some(connect::WAIT))) {
        let e = super::with_relay_answer(e.into(), token.as_ref());
        return Err(failed(callback, e));
    }
    // Closed while the browser hands over its invitation, so that the database's write lock is
    // not held while a person acts (NXS-668); opened again to pair.
    drop(engine);
    callback.redirect(&run.page(
        stage,
        &[
            ("step", "pair"),
            ("identity", &identity),
            ("join", "browser"),
        ],
    ));
    let request = run
        .pair_request(stage, connect::WAIT)
        .map_err(sign_in::broker_error)?;
    let Some(invitation) = request.get("invitation").map(str::to_owned) else {
        request.refused("The browser handed over no invitation. You can close this tab.");
        return Err(CliError {
            kind: Kind::Validation,
            msg: "the connect page handed over no invitation".to_owned(),
        });
    };
    let engine = match super::engine_for(dir, host, options.clone()) {
        Ok((engine, _)) => engine,
        Err(e) => {
            request.failed("nxs could not pair this browser. You can close this tab.");
            return Err(e);
        }
    };
    match block_on(engine.device_pair_through_relay(&invitation)) {
        Ok(_) => {
            request.paired("Handed over to nxs. You can close this tab.");
            Ok(("browser", identity))
        }
        Err(e) => {
            request.failed("nxs could not pair this browser. You can close this tab.");
            Err(e.into())
        }
    }
}

/// Whether the device's own account, `own` when the setup began, is still fresh, asked again
/// before anything moves: the connect page's word on it proves nothing (RFC 0012, "The connect
/// URL").
fn still_fresh(dir: &Path, options: &Options, own: Own) -> Result<bool, CliError> {
    Ok(own == Own::Fresh && block_on(Engine::device_own_with(dir, options.clone()))? == Own::Fresh)
}

/// How `nxs` joins the person's account: in its own database, or `beside` the account the device
/// holds, whose fresh repository space then moves into the person's account and is added to
/// `moved`, when that account `holds_named`, the space `nexus-flow.toml` names. A copy that may `merge` is merged into the account's space of its origin instead and
/// added to `merged`, or, `fresh`, moves when the account holds none; `cancelled` once the person
/// left the menu of spaces with Esc.
struct Joins<'a> {
    beside: bool,
    holds_named: bool,
    moved: &'a mut Vec<MovedSpace>,
    merge: bool,
    fresh: bool,
    merged: &'a mut Vec<MergedSpace>,
    cancelled: &'a mut bool,
}

/// What every step of leg 2 runs in: the repository, the host, the device, the stage and the run.
struct Leg<'a> {
    dir: &'a Path,
    host: &'a Arc<dyn Host>,
    options: &'a Options,
    stage: &'a Stage,
    run: &'a Run,
}

/// Leg 2 when the person's account is another device's (`pair`): opens this device's database for
/// pairing, beside the account it holds when `joins` says so, and sends the page its invitation
/// with `join=nxs`. When the page's device holds the account, it takes the account to join from it,
/// going on only when it is `identity`, the backend's, waits for that account's answer through the
/// relay and sends the page on with `step=go`. When the page is no device of the account either and
/// hands over its own invitation (`join=both`), it keeps that hand-off open and asks the account to
/// pair it as RFC 0001's "Signing in on a new machine" does without a scan
/// ([`confirmed_on_a_device`]). Once paired it moves the repository space when it joined beside, syncs,
/// and writes this device's own records, and those of the account's other devices in the moved
/// space; with `join=both` it then pairs the browser through the relay, and only then answers the
/// page. Gives who joined, the account's identity and the way `nxs` was paired.
fn nxs_joins(
    leg: &Leg<'_>,
    callback: Callback,
    identity: String,
    joins: Joins<'_>,
    stdin: &mut dyn Read,
    lines: &mut Lines<'_>,
) -> Result<(&'static str, String, &'static str), CliError> {
    let Leg {
        dir,
        host,
        options,
        stage,
        run,
    } = *leg;
    let requested = match joins.beside {
        true => block_on(Engine::device_join_leave_account_with(dir, options.clone())),
        false => block_on(Engine::device_join_request_with(dir, options.clone())),
    };
    let joining = match requested {
        Ok(joining) => joining,
        Err(e) => {
            callback.page("Setting up sync did not finish. You can close this tab.");
            return Err(e.into());
        }
    };
    callback.redirect(&run.page(
        stage,
        &[
            ("step", "pair"),
            ("identity", &identity),
            ("join", "nxs"),
            ("invitation", &joining.invitation),
        ],
    ));
    let request = run
        .pair_request(stage, connect::WAIT)
        .map_err(sign_in::broker_error)?;
    // The page is no device of the account either when it hands over its own invitation instead
    // of its account (RFC 0012, "Neither is a device yet", `join=both`).
    let browser = match (request.get("account"), request.get("invitation")) {
        (None, Some(invitation)) => Some(invitation.to_owned()),
        _ => None,
    };
    if browser.is_none() && request.get("account") != Some(identity.as_str()) {
        request.refused("This browser holds another account than manufakt.io names. nxs paired nothing. You can close this tab.");
        return Err(CliError {
            kind: Kind::Conflict,
            msg: "the browser's device holds another account than manufakt.io's backend names, so nxs paired nothing: sign in on manufakt.io with the account this browser holds, and run nxs sync again".to_owned(),
        });
    }
    let engine = match super::engine_for(dir, host, options.clone()) {
        Ok((engine, _)) => engine,
        Err(e) => {
            request.failed("nxs could not wait for the pairing. You can close this tab.");
            return Err(e);
        }
    };
    let (request, way) = match browser {
        None => {
            let wait = match block_on(engine.device_wait_for_pairing(&identity)) {
                Ok(wait) => wait,
                Err(e) => {
                    request.failed("nxs could not wait for the pairing. You can close this tab.");
                    return Err(e.into());
                }
            };
            request.redirect(&run.page(stage, &[("step", "go")]));
            block_on(wait.completed()).map_err(Error::from)?;
            (None, "browser")
        }
        Some(_) => match confirmed_on_a_device(&engine, &identity, stdin, lines) {
            Ok(way) => (Some(request), way),
            Err(e) => {
                request.failed(
                    "nxs could not join your account. nxs paired nothing. You can close this tab.",
                );
                return Err(e);
            }
        },
    };
    drop(engine);
    lines.done("This machine is a device of your account");
    let records = joined_records(dir, host, options, joins, stdin, lines);
    let (request, browser) = match (request, browser) {
        (Some(request), Some(browser)) => (request, browser),
        _ => return records.map(|()| ("nxs", identity, way)),
    };
    if let Err(e) = records {
        request.failed("nxs could not finish joining your account. nxs paired nothing. You can close this tab.");
        return Err(e);
    }
    lines.wait("Adding your browser to your account");
    let paired = super::engine_for(dir, host, options.clone())
        .and_then(|(engine, _)| Ok(block_on(engine.device_pair_through_relay(&browser))?));
    match paired {
        Ok(_) => {
            request.paired("Handed over to nxs. You can close this tab.");
            lines.done("Your browser is a device of your account");
            Ok(("both", identity, way))
        }
        Err(e) => {
            request.failed("nxs could not pair this browser. You can close this tab.");
            Err(e)
        }
    }
}

/// Asks the account `identity` to pair this device, waiting to be paired in `engine`'s database,
/// as RFC 0001's "Signing in on a new machine" does without a scan: posts a request to the
/// account's pairing mailbox, waits until a device of the account challenged it with `nxs member
/// requests`, shows the two words at the positions that device drew for the person to type there
/// (NoCentralDB 0.7, NXS-578), and waits until that device accepted, unless the person stops it
/// with Ctrl-C. Gives the way it was paired, `words`; the scan, once a phone app of the account can
/// read it, is to be offered here beside the words (NXS-386).
fn confirmed_on_a_device(
    engine: &Engine,
    identity: &str,
    stdin: &mut dyn Read,
    lines: &mut Lines<'_>,
) -> Result<&'static str, CliError> {
    let mut requested = block_on(engine.device_request_pairing(identity)).map_err(|e| match e {
        Error::RelayPairing(PairingError::NoMailbox) => CliError {
            kind: Kind::NotFound,
            msg: "the relay holds no pairing mailbox for your account yet: open the requests once on a device of the account (nxs member requests, or manufakt.io's requests), then run nxs sync again".to_owned(),
        },
        e => e.into(),
    })?;
    lines.note("Your account already has devices. On one of them, run nxs member requests and answer this machine's request.");
    lines.note(&format!("The request lapses at {}", requested.until()));
    let mut stop = lines.hold_stop();
    lines.wait("Waiting for one of your devices to answer this machine's request (Ctrl-C stops)");
    lines.listen(stdin);
    let challenge = unless_stopped(requested.challenged(), &mut stop)?;
    let [first, second] = challenge.positions;
    let [one, two] = &challenge.words;
    lines.note("Type these two words there, each shown after its position:");
    lines.link(&format!("{first:>2} {one}   {second:>2} {two}"));
    lines.wait("Waiting for that device to accept this machine (Ctrl-C stops)");
    lines.listen(stdin);
    unless_stopped(requested.completed(), &mut stop)?;
    Ok("words")
}

/// Waits until `pairing`, a step of this device's pairing, resolves, unless the person stops it
/// with Ctrl-C first, which withdraws the request and fails as a request that lapsed does.
fn unless_stopped<T>(
    pairing: impl Future<Output = Result<T, PairingError>>,
    stop: &mut Held,
) -> Result<T, CliError> {
    let mut pairing = std::pin::pin!(pairing);
    block_on(std::future::poll_fn(|cx| {
        if let Poll::Ready(done) = pairing.as_mut().poll(cx) {
            return Poll::Ready(done.map_err(|e| Error::from(e).into()));
        }
        match std::pin::Pin::new(&mut *stop).poll(cx) {
            Poll::Ready(()) => {
                Poll::Ready(Err(
                    Error::from(PairingError::Expired { reason: None }).into()
                ))
            }
            Poll::Pending => Poll::Pending,
        }
    }))
}

/// Once this device was paired: moves the repository space when it joined beside the account it
/// held, syncs, and writes this device's own records, and those of the account's other devices in
/// the moved space.
fn joined_records(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: &Options,
    joins: Joins<'_>,
    stdin: &mut dyn Read,
    lines: &mut Lines<'_>,
) -> Result<(), CliError> {
    let mut moves = joins.beside && joins.holds_named;
    if joins.beside && joins.merge {
        // The account's spaces are seen only once the device is in the account: they come in
        // before the copy looks for the space to merge into (RFC 0012, "The order of the setup").
        match merge::after_pairing(dir, host, options, stdin, lines)? {
            Merge::Done(merged) => {
                joins.merged.push(merged);
                moves = false;
            }
            Merge::Cancelled => {
                *joins.cancelled = true;
                return Ok(());
            }
            Merge::NoSpace if joins.fresh => {}
            Merge::NoSpace => return Err(merge::no_space()),
        }
    }
    if moves {
        // `nexus-flow.toml` names the old space until it moves, which the database paired beside
        // the old one does not hold, so the space moves before the first sync waits for it.
        let moved = block_on(Engine::device_move_space_with(dir, options.clone()))?;
        joins.moved.push(moved);
    }
    // A checkout whose `nexus-flow.toml` names no space has no repository to open: the account's
    // spaces are brought in, and the device's own records written there, on its database alone,
    // before the space is found or created (RFC 0012, "The space, found or created").
    if repository_space(dir)?.is_none() {
        let (mut engine, token) = super::account_engine(host, options)?;
        block_on(engine.device_catch_up(Some(connect::WAIT)))
            .map_err(|e| super::with_relay_answer(e.into(), token.as_ref()))?;
        return Ok(());
    }
    if !moves {
        holds_the_named_space(dir, host, options, lines, false)?;
    }
    // The spaces the pairing added reach this device with the first sync; its own records are
    // written once it holds them.
    let (mut engine, token) = super::device_engine(dir, host, options.clone())?;
    block_on(engine.sync(Some(connect::WAIT)))
        .map_err(|e| super::with_relay_answer(e.into(), token.as_ref()))?;
    drop(engine);
    let (mut engine, _) = super::device_engine(dir, host, options.clone())?;
    block_on(engine.device_write_own_records())?;
    if moves {
        // NoCentralDB adds the account's other devices to the space created again once the
        // account space, which lists them, reached this device, and the sync above does not wait
        // for the account space (NXS-672). The setup waits for them, holding no write lock
        // (NXS-668), but only for a while: their records are a label the next sync writes too
        // (NXS-647). It waits for one other device of the account, not for all of them: one the
        // account space brings later gets its record when a device of the account next syncs.
        lines.wait("Waiting for your account's other devices to join the space");
        let joined = block_on(engine.device_wait_for_account_devices(host.account_devices_wait()))?;
        match joined {
            true => lines.done("Your account's other devices are in the space"),
            false => lines.note(
                "Your account's other devices get their role in this space when they next sync",
            ),
        }
        // Their records are written with the device's role (NXS-275), on an engine opened afresh
        // under the write lock.
        drop(engine);
        let (fresh, _) = super::device_engine(dir, host, options.clone())?;
        engine = fresh;
        block_on(engine.device_write_account_records())?;
        // The space created again has a factory space of its own, still empty: the shipped
        // defaults go into it as `nxs init` installs them, once the account's devices are in
        // the space, so their large changes cannot hold back that sync (NXS-636).
        block_on(engine.factory_install(Some(dir), false))?;
    }
    Ok(())
}

/// Fails unless the account this device is in holds the space `nexus-flow.toml` names, once that
/// space reached the device: a device in an account without it would wait for it in vain, and nxs
/// never replaces a committed space id it did not create on this device (NXS-670). The space
/// comes when a device of the account that holds it adds this one, which a device that did not
/// pair it does only when it next syncs: the setup waits for that space, not for the list of
/// spaces to stay the same (NXS-701). When the file's `[sync] account` is the account the device
/// joined, the account holds the space, and a wait as long as the wait for the browser ends in
/// `timeout`; otherwise a wait of half a minute ends in `conflict`. An account the device just
/// `created` holds no space of anyone, and nothing is waited for.
fn holds_the_named_space(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: &Options,
    lines: &mut Lines<'_>,
    created: bool,
) -> Result<(), CliError> {
    let holds = || block_on(Engine::device_holds_named_space_with(dir, options.clone()));
    if holds()? {
        return Ok(());
    }
    if created {
        return Err(not_the_project_s_account());
    }
    let joined = block_on(Engine::device_account_with(options.clone()))?;
    let projects = joined.is_some() && repository_account(dir)? == joined;
    let wait = host.named_space_wait(projects);
    let start = Instant::now();
    lines.wait(&format!("Waiting for another device of your account to add this machine to the project's space: {ADD}"));
    loop {
        let (mut engine, token) = super::account_engine(host, options)?;
        block_on(engine.device_catch_up(Some(connect::WAIT)))
            .map_err(|e| super::with_relay_answer(e.into(), token.as_ref()))?;
        drop(engine);
        if holds()? {
            lines.done("This machine is in the project's space");
            return Ok(());
        }
        if start.elapsed() >= wait {
            break;
        }
    }
    Err(match projects {
        true => the_project_s_space_did_not_come(wait),
        false => not_yet_or_not_the_project_s_account(wait),
    })
}

/// What the person does so that a device of the account adds this one to the project's space: a
/// device adds the account's other devices when it syncs, as manufakt.io's page does while it is
/// open (NXS-701).
const ADD: &str =
    "run nxs sync on a device of your account that has the project, or open manufakt.io on it";

/// A device in the account `nexus-flow.toml` names, which the project's space did not reach
/// within `wait` (NXS-701).
fn the_project_s_space_did_not_come(wait: Duration) -> CliError {
    CliError {
        kind: Kind::Timeout,
        msg: format!("this device is in the manufakt.io account nexus-flow.toml names, but the project's space did not reach it within {}: another device of the account has to add this one. To finish, {ADD}, then run nxs sync again here. nxs kept the space id in nexus-flow.toml", said(wait)),
    }
}

/// A device that joined an account, which the project's space did not reach within `wait`, in a
/// checkout whose `nexus-flow.toml` names no account: the account may not hold the space, or no
/// device of it added this one yet (NXS-701).
fn not_yet_or_not_the_project_s_account(wait: Duration) -> CliError {
    CliError {
        kind: Kind::Conflict,
        msg: format!("this device is in your manufakt.io account, but the project's space that nexus-flow.toml names did not reach it within {}, and nxs kept that space id in nexus-flow.toml. Either that account does not hold the project's space: run nxs sign-out, then nxs sync with the account that holds it, or ask someone in the project to share the space with your account. Or no device of your account has added this one to it yet: {ADD}, then run nxs sync again here", said(wait)),
    }
}

/// `wait` as the person reads it: in minutes from two minutes on, else in seconds.
fn said(wait: Duration) -> String {
    match wait.as_secs() {
        secs if secs >= 120 => format!("{} minutes", secs / 60),
        1 => "1 second".to_owned(),
        secs => format!("{secs} seconds"),
    }
}

/// A device in an account which does not hold the space `nexus-flow.toml` names (NXS-670).
fn not_the_project_s_account() -> CliError {
    CliError {
        kind: Kind::Conflict,
        msg: "this device is in your manufakt.io account, but that account does not hold the project's space that nexus-flow.toml names, and nxs kept that space id in nexus-flow.toml: run nxs sign-out, then nxs sync with the account that holds the project's space, or ask someone in the project to share the space with your account".to_owned(),
    }
}

/// Signs the device in to `stage` again after its sign-in lapsed: leg 1 alone, without the menu
/// and the pairing (RFC 0012, "When the sign-in lapses").
pub fn sign_in_again(
    host: &Arc<dyn Host>,
    options: &Options,
    stage: Stage,
    stdin: &mut dyn Read,
    lines: &mut Lines<'_>,
) -> Result<(), CliError> {
    let (signed_in, callback, _) = sign_in_with(
        host,
        options,
        stage,
        Own::Kept,
        "Waiting for you to sign in again in the browser (Ctrl-C cancels)",
        stdin,
        lines,
    )?;
    callback.page("You are signed in to manufakt.io again. You can close this tab.");
    lines.done(&signed(&signed_in, "Signed in again"));
    Ok(())
}

/// A device signed in to `signed` that syncs a repository whose `nexus-flow.toml` names `named`:
/// a device database syncs through one relay (RFC 0012, "Where the choice is stored").
pub fn other_stage(signed: &str, named: &str) -> CliError {
    CliError {
        kind: Kind::Conflict,
        msg: format!(
            "this device syncs through manufakt.io's {signed} stage, but nexus-flow.toml names the {named} stage; a device syncs every repository through one stage: run nxs sign-out, then nxs sync, to move every repository on this device to {named}"
        ),
    }
}

/// Signs in through the connect page, which [`hand_off`] opens with `own` in its URL, and then
/// shows the step `waiting` until the person is back.
fn sign_in_with(
    host: &Arc<dyn Host>,
    options: &Options,
    stage: Stage,
    own: Own,
    waiting: &str,
    stdin: &mut dyn Read,
    lines: &mut Lines<'_>,
) -> Result<(SignedIn, Callback, Run), CliError> {
    let opener = Arc::clone(host);
    sign_in::through_connect(Arc::clone(host), options, stage, own, |url| {
        hand_off(url, waiting, &*opener, stdin, lines)
    })
}

/// Opens `url` in the system browser at once and says so, with `c` for the link; shows the link
/// on its own when no browser opens, which without a terminal ends the setup, since the person
/// would paste a code there (RFC 0012, "The output"). Then shows the step `waiting` and listens
/// for the keys the person presses while it lasts.
fn hand_off(
    url: &str,
    waiting: &str,
    host: &dyn Host,
    stdin: &mut dyn Read,
    lines: &mut Lines<'_>,
) -> Result<(), CliError> {
    match host.open_browser(url) {
        Ok(()) => {
            lines.note(&format!("Opened {} in your browser", page_host(url)));
            lines.hint("No browser here? Press c for the link.");
            lines.offer(url);
        }
        Err(_) if lines.live() => {
            lines.note("No browser opened here. Open this link in a browser:");
            lines.link(url);
        }
        Err(e) => {
            return Err(CliError {
                kind: Kind::TerminalRequired,
                msg: format!("no browser could be opened on this machine ({e}), and signing in without one needs a terminal: run nxs sync in a terminal"),
            })
        }
    }
    lines.wait(waiting);
    lines.listen(stdin);
    Ok(())
}

/// The host of the page `url` names, as the line that says the browser opened shows it.
fn page_host(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_else(|| "manufakt.io".to_owned())
}

/// Shows the menu of endpoints and reads the person's keys from `stdin` until they choose a
/// stage the build offers; `None` when they cancel with Esc or Ctrl-C, or the input ends.
fn menu(
    host: &Arc<dyn Host>,
    named: Option<&str>,
    stdin: &mut dyn Read,
    lines: &mut Lines<'_>,
) -> Result<Option<Stage>, CliError> {
    let mut menu = Menu::new(host.offered(), named).ok_or_else(|| CliError {
        kind: Kind::Validation,
        msg: "this build of nxs offers no stage of manufakt.io".to_owned(),
    })?;
    let _raw = lines.raw();
    let style = lines.style();
    let mut said: Option<String> = None;
    let mut drawn = 0;
    loop {
        let screen = menu.screen(&style, said.as_deref());
        lines.redraw(drawn, &screen);
        drawn = screen.len();
        let mut bytes = [0u8; 64];
        let n = loop {
            match stdin.read(&mut bytes) {
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
                Ok(0) | Err(_) => return Ok(None),
                Ok(n) => break n,
            }
        };
        for key in keys(&bytes[..n]) {
            match menu.press(key) {
                Step::Chosen(stage) => {
                    lines.erase(drawn);
                    return sign_in::chosen(Path::new("."), host, Some(&stage)).map(Some);
                }
                Step::Cancelled => return Ok(None),
                Step::Explained(why) => said = Some(why),
                Step::Moved => said = None,
                Step::Ignored => {}
            }
        }
    }
}
