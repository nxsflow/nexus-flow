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
//! page on with `step=go`, and writes its own records once paired (NXS-451). A device that holds an
//! account of its own stops before leg 2 with `conflict`.
//!
//! The menu is shown only where a person reads and types: stdin and stdout are terminals, as `nxs
//! member requests` answers only there (NXS-459). Each step is one line ([`super::lines`]); the
//! move of a space into the account (NXS-538) adds its own line where `rehomed` names one.

use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use nexus_flow_facade::{
    repository_stage, write_repository_stage, DeviceSettings, Engine, Error, Options,
};
use serde::Serialize;

use super::lines::{Answer, Lines};
use super::menu::{keys, Menu, Step};
use crate::account_check::{self, Check};
use crate::block_on::block_on;
use crate::cmd::sign_in::{self, SignedIn};
use crate::error::{CliError, Kind};
use crate::manufaktio::connect::{self, Callback, Run};
use crate::manufaktio::{Host, Stage};

/// What the setup adds to `nxs sync`'s output (RFC 0012, "The output").
#[derive(Debug, Clone, Serialize)]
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
    /// Whether the setup wrote `[sync] stage` into `nexus-flow.toml`.
    stage_written: bool,
    /// When this machine paired into the account the backend named: whether the person
    /// confirmed it, or that the check waits for `nxs account confirm` (NXS-540).
    #[serde(skip_serializing_if = "Option::is_none")]
    account_check: Option<Check>,
}

impl Setup {
    /// Whether the check of the account this machine paired into still waits for its answer,
    /// so the machine does not sync yet.
    pub fn pending(&self) -> bool {
        self.account_check
            .as_ref()
            .is_some_and(|check| check.state == "pending")
    }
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
    let (signed_in, callback, run) = sign_in_with(
        host,
        options,
        stage.clone(),
        "Waiting for you in the browser (Ctrl-C cancels)",
        stdin,
        lines,
    )?;
    lines.done(&signed(&signed_in, "Signed in"));
    let stage_written = write_repository_stage(dir, &signed_in.stage)?;
    let mut account_check = None;
    let (joined, identity) = match (signed_in.account, &signed_in.account_identity) {
        ("pair", _) if signed_in.left_behind => {
            callback.page("Setting up sync did not finish. You can close this tab.");
            return Err(CliError {
                kind: Kind::Conflict,
                msg: "your manufakt.io account is another device's, and this device holds an account of its own, which pairing would leave behind: run nxs device join --request --leave-account to pair beside it".to_owned(),
            });
        }
        ("pair", Some(identity)) => {
            lines.wait("Waiting for your browser to add this machine to your account");
            let joined = nxs_joins(dir, host, options, &stage, callback, &run, identity.clone())?;
            lines.done("This machine is a device of your account");
            let check = confirm(dir, options, stdin, lines)?;
            if check.state == "confirmed" {
                finish_join(dir, host, options)?;
            }
            account_check = Some(check);
            joined
        }
        _ => {
            lines.wait("Waiting for your browser to join your account");
            let joined = browser_joins(dir, host, options, &stage, callback, &run)?;
            lines.done("Your browser is a device of your account");
            joined
        }
    };
    // The spaces moved into the person's account (NXS-538), each with a line of its own.
    let rehomed: Vec<serde_json::Value> = Vec::new();
    for space in &rehomed {
        let name = space["name"].as_str().unwrap_or_default();
        lines.done(&format!("Space {name} moved into your account"));
    }
    Ok(Some(Setup {
        stage: signed_in.stage,
        account: signed_in.account,
        account_identity: Some(identity),
        joined,
        way: "browser",
        rehomed,
        stage_written,
        account_check,
    }))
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
    let (mut engine, token) = match super::device_engine(dir, host, options.clone()) {
        Ok(opened) => opened,
        Err(e) => return Err(failed(callback, e)),
    };
    if let Err(e) = block_on(engine.sync(Some(connect::WAIT))) {
        let e = super::with_relay_answer(e.into(), token.as_ref());
        return Err(failed(callback, e));
    }
    callback.redirect(&run.page(
        stage,
        &[
            ("step", "pair"),
            ("identity", &identity),
            ("join", "browser"),
        ],
    ));
    let request = run
        .pair_request(connect::WAIT)
        .map_err(sign_in::broker_error)?;
    let Some(invitation) = request.get("invitation").map(str::to_owned) else {
        request.page("The browser handed over no invitation. You can close this tab.");
        return Err(CliError {
            kind: Kind::Validation,
            msg: "the connect page handed over no invitation".to_owned(),
        });
    };
    match block_on(engine.device_pair_through_relay(&invitation)) {
        Ok(_) => {
            request.page("Handed over to nxs. You can close this tab.");
            Ok(("browser", identity))
        }
        Err(e) => {
            request.page("nxs could not pair this browser. You can close this tab.");
            Err(e.into())
        }
    }
}

/// Leg 2 when the person's account is another device's and this device holds none (`pair`):
/// opens this device's database for pairing, sends the page its invitation with `join=nxs`, and
/// takes the account to join from the page's device, going on only when it is `identity`, the
/// backend's. Then waits for that account's answer through the relay, sends the page on with
/// `step=go`, and once paired syncs and writes this device's own records. Gives who joined and the
/// account's identity.
fn nxs_joins(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: &Options,
    stage: &Stage,
    callback: Callback,
    run: &Run,
    identity: String,
) -> Result<(&'static str, String), CliError> {
    let joining = match block_on(Engine::device_join_request_with(dir, options.clone())) {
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
        .pair_request(connect::WAIT)
        .map_err(sign_in::broker_error)?;
    if request.get("account").is_none() && request.get("invitation").is_some() {
        // The page is no device of the account either and handed over its own invitation
        // (RFC 0012, "Neither is a device yet", `join=both`), which this version does not build.
        request.page("Neither this browser nor nxs is a device of your account yet. nxs paired nothing. You can close this tab.");
        return Err(CliError {
            kind: Kind::Validation,
            msg: "neither this browser nor this machine is a device of your manufakt.io account yet, and nxs does not yet pair both in one run: pair this machine first with nxs device join, then run nxs sync again".to_owned(),
        });
    }
    if request.get("account") != Some(identity.as_str()) {
        request.page("This browser holds another account than manufakt.io names. nxs paired nothing. You can close this tab.");
        return Err(CliError {
            kind: Kind::Conflict,
            msg: "the browser's device holds another account than manufakt.io's backend names, so nxs paired nothing: sign in on manufakt.io with the account this browser holds, and run nxs sync again".to_owned(),
        });
    }
    let waited = super::device_engine(dir, host, options.clone()).and_then(|(engine, _)| {
        let wait = block_on(engine.device_wait_for_pairing(&identity))?;
        Ok((engine, wait))
    });
    let (engine, wait) = match waited {
        Ok(waited) => waited,
        Err(e) => {
            request.page("nxs could not wait for the pairing. You can close this tab.");
            return Err(e);
        }
    };
    request.redirect(&run.page(stage, &[("step", "go")]));
    block_on(wait.completed()).map_err(Error::from)?;
    drop(engine);
    Ok(("nxs", identity))
}

/// Confirms the account this machine just paired into (NXS-540): draws three positions of its
/// fingerprint and shows each with its word, for the person to type on a device they already use.
/// In a terminal it asks whether that device confirmed them, with no timeout: a yes confirms the
/// account, a no or a stopped prompt leaves it. Without a terminal the check waits for `nxs
/// account confirm`.
fn confirm(
    dir: &Path,
    options: &Options,
    stdin: &mut dyn Read,
    lines: &mut Lines<'_>,
) -> Result<Check, CliError> {
    let words = account_check::start(dir, options)?;
    if !lines.live() {
        return Ok(Check::pending(words));
    }
    let mut shown = account_check::shown(&words).into_iter();
    if let Some(first) = shown.next() {
        lines.note(&first);
    }
    for line in shown {
        lines.item(line.trim_start());
    }
    match lines.ask("Did your trusted device confirm these words?", stdin) {
        Answer::Yes => {
            account_check::clear(options)?;
            lines.done("Your account is confirmed");
            Ok(Check::confirmed())
        }
        Answer::No => Err(account_check::leave(
            dir,
            options,
            "your trusted device did not confirm the words",
        )),
        Answer::Stopped => Err(account_check::leave(
            dir,
            options,
            "the confirmation was stopped before an answer",
        )),
    }
}

/// Finishes this machine's joining once its account is confirmed: the spaces the pairing added
/// reach it with the first sync, and its own records are written once it holds them.
pub(crate) fn finish_join(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: &Options,
) -> Result<(), CliError> {
    let (mut engine, token) = super::device_engine(dir, host, options.clone())?;
    block_on(engine.sync(Some(connect::WAIT)))
        .map_err(|e| super::with_relay_answer(e.into(), token.as_ref()))?;
    drop(engine);
    let (engine, _) = super::device_engine(dir, host, options.clone())?;
    block_on(engine.device_write_own_records())?;
    Ok(())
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

/// Signs in through the connect page, which [`hand_off`] opens, and then shows the step `waiting`
/// until the person is back.
fn sign_in_with(
    host: &Arc<dyn Host>,
    options: &Options,
    stage: Stage,
    waiting: &str,
    stdin: &mut dyn Read,
    lines: &mut Lines<'_>,
) -> Result<(SignedIn, Callback, Run), CliError> {
    let opener = Arc::clone(host);
    sign_in::through_connect(Arc::clone(host), options, stage, |url| {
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
