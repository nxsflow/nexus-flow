//! The setup `nxs sync` runs when nothing is set up (RFC 0012, "The flow, in order"; NXS-536):
//! the device has no relay of its own and no sign-in to manufakt.io. In a terminal it offers the
//! stages of the build's ring in a menu, with the stage `nexus-flow.toml` names preselected, hands
//! the browser manufakt.io's connect URL ("Press Enter to open the browser, or copy this URL"),
//! signs the device in through it ([`sign_in::through_connect`]), records the stage in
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
//! The setup runs only where a person reads and types: stdin and stdout are terminals, as `nxs
//! member requests` answers only there (NXS-459). The menu and the URL go to the terminal.

use std::io::{BufRead, Read};
use std::path::Path;
use std::sync::Arc;

use nexus_flow_facade::{
    repository_stage, write_repository_stage, DeviceSettings, Engine, Error, Options,
};
use serde::Serialize;

use crate::block_on::block_on;
use crate::cmd::session::Ask;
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
    /// Whether the setup wrote `[sync] stage` into `nexus-flow.toml`.
    stage_written: bool,
}

/// The entries of the menu, in its order: the stage, what the menu shows, and which builds offer
/// it.
const ENTRIES: [(&str, &str, &str); 2] = [
    ("staging", "staging.manufakt.io", "alpha and beta builds"),
    ("prod", "manufakt.io", "stable builds"),
];

/// The line the menu shows for "your own URL", which cannot be chosen yet.
const OWN_URL: &str =
    "Not supported in this flow yet. `nxs sync --relay <url>` sets a relay without sign-in.";

/// Whether nothing is set up for sync on the device `options` names: no relay of its own and no
/// sign-in to manufakt.io.
pub fn needed(options: &Options) -> Result<bool, CliError> {
    let settings = DeviceSettings::read(&options.data).map_err(Error::from)?;
    Ok(settings.relay.is_none() && settings.manufaktio.is_none())
}

/// Whether `ask` reaches a person who reads and types in a terminal.
pub fn in_terminal(ask: &Ask<'_>) -> bool {
    ask.typed && ask.screen
}

/// Sets up sync for the repository at or above `dir`, on the device `options` names: through the
/// menu, or for `given`, and through the connect page.
pub fn run(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: &Options,
    given: Option<&str>,
    ask: &mut Ask<'_>,
) -> Result<Setup, CliError> {
    if !in_terminal(ask) {
        return Err(match given {
            Some(_) => CliError {
                kind: Kind::TerminalRequired,
                msg: "setting up sync through manufakt.io needs a terminal, where you choose and confirm: run nxs sync --stage in a terminal".to_owned(),
            },
            None => CliError {
                kind: Kind::Validation,
                msg: "this device has no sync set up yet: run nxs sync in a terminal to set it up through manufakt.io, or nxs sync --relay <url> for a relay without sign-in".to_owned(),
            },
        });
    }
    let named = repository_stage(dir).ok().flatten();
    let stage = match given {
        Some(_) => sign_in::chosen(dir, host, given)?,
        None => menu(host, named.as_deref(), ask)?,
    };
    if let Some(named) = named.as_deref().filter(|named| *named != stage.name) {
        return Err(other_stage(&stage.name, named));
    }
    let (signed_in, callback, run) = sign_in_with(
        host,
        options,
        stage.clone(),
        "Press Enter to open the browser, or copy this URL",
        ask,
    )?;
    let stage_written = write_repository_stage(dir, &signed_in.stage)?;
    let (joined, identity) = match (signed_in.account, &signed_in.account_identity) {
        ("pair", _) if signed_in.left_behind => {
            callback.page("Setting up sync did not finish. You can close this tab.");
            return Err(CliError {
                kind: Kind::Conflict,
                msg: "your manufakt.io account is another device's, and this device holds an account of its own, which pairing would leave behind: run nxs device join --request --leave-account to pair beside it".to_owned(),
            });
        }
        ("pair", Some(identity)) => {
            nxs_joins(dir, host, options, &stage, callback, &run, identity.clone())?
        }
        _ => browser_joins(dir, host, options, &stage, callback, &run)?,
    };
    Ok(Setup {
        stage: signed_in.stage,
        account: signed_in.account,
        account_identity: Some(identity),
        joined,
        way: "browser",
        rehomed: Vec::new(),
        stage_written,
    })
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
        .pair_request(stage, connect::WAIT)
        .map_err(sign_in::broker_error)?;
    let Some(invitation) = request.get("invitation").map(str::to_owned) else {
        request.refused("The browser handed over no invitation. You can close this tab.");
        return Err(CliError {
            kind: Kind::Validation,
            msg: "the connect page handed over no invitation".to_owned(),
        });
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
        .pair_request(stage, connect::WAIT)
        .map_err(sign_in::broker_error)?;
    if request.get("account").is_none() && request.get("invitation").is_some() {
        // The page is no device of the account either and handed over its own invitation
        // (RFC 0012, "Neither is a device yet", `join=both`), which this version does not build.
        request.refused("Neither this browser nor nxs is a device of your account yet. nxs paired nothing. You can close this tab.");
        return Err(CliError {
            kind: Kind::Validation,
            msg: "neither this browser nor this machine is a device of your manufakt.io account yet, and nxs does not yet pair both in one run: pair this machine first with nxs device join, then run nxs sync again".to_owned(),
        });
    }
    if request.get("account") != Some(identity.as_str()) {
        request.refused("This browser holds another account than manufakt.io names. nxs paired nothing. You can close this tab.");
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
            request.failed("nxs could not wait for the pairing. You can close this tab.");
            return Err(e);
        }
    };
    request.redirect(&run.page(stage, &[("step", "go")]));
    block_on(wait.completed()).map_err(Error::from)?;
    drop(engine);
    // The spaces the pairing added reach this device with the first sync; its own records are
    // written once it holds them.
    let (mut engine, token) = super::device_engine(dir, host, options.clone())?;
    block_on(engine.sync(Some(connect::WAIT)))
        .map_err(|e| super::with_relay_answer(e.into(), token.as_ref()))?;
    drop(engine);
    let (engine, _) = super::device_engine(dir, host, options.clone())?;
    block_on(engine.device_write_own_records())?;
    Ok(("nxs", identity))
}

/// Signs the device in to `stage` again after its sign-in lapsed: leg 1 alone, without the menu
/// and the pairing (RFC 0012, "When the sign-in lapses").
pub fn sign_in_again(
    host: &Arc<dyn Host>,
    options: &Options,
    stage: Stage,
    ask: &mut Ask<'_>,
) -> Result<(), CliError> {
    let (_, callback, _) = sign_in_with(
        host,
        options,
        stage,
        "Press Enter to sign in again, or copy this URL",
        ask,
    )?;
    callback.page("You are signed in to manufakt.io again. You can close this tab.");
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

/// Signs in through the connect page, handing the person the URL with `prompt`.
fn sign_in_with(
    host: &Arc<dyn Host>,
    options: &Options,
    stage: Stage,
    prompt: &str,
    ask: &mut Ask<'_>,
) -> Result<(SignedIn, Callback, Run), CliError> {
    let opener = Arc::clone(host);
    sign_in::through_connect(Arc::clone(host), options, stage, |url| {
        hand_off(url, prompt, opener, ask)
    })
}

/// Shows `url` with `prompt`, and opens it in the system browser once the person presses Enter.
/// The process's own stdin is read on a thread of its own, so the browser that someone opened from
/// the copied URL comes back while nothing is typed.
fn hand_off(
    url: &str,
    prompt: &str,
    host: Arc<dyn Host>,
    ask: &mut Ask<'_>,
) -> Result<(), CliError> {
    let _ = write!(ask.out, "{prompt}:\n\n  {url}\n\n");
    let _ = ask.out.flush();
    if ask.process {
        // This thread stays blocked on stdin until the process exits when nobody presses Enter,
        // so a later prompt in the same process would race it for input (accepted for now).
        let url = url.to_owned();
        std::thread::spawn(move || {
            let mut line = String::new();
            if std::io::stdin()
                .lock()
                .read_line(&mut line)
                .is_ok_and(|n| n > 0)
            {
                let _ = host.open_browser(&url);
            }
        });
        return Ok(());
    }
    read_line(ask.stdin);
    sign_in::open(&*host, url)
}

/// Shows the menu of stages and reads the person's choice: Enter takes the preselected one.
fn menu(host: &Arc<dyn Host>, named: Option<&str>, ask: &mut Ask<'_>) -> Result<Stage, CliError> {
    let offered = host.offered();
    let preselected = named
        .filter(|named| offered.iter().any(|o| o == named))
        .map(str::to_owned)
        .or_else(|| offered.first().cloned())
        .ok_or_else(|| CliError {
            kind: Kind::Validation,
            msg: "this build of nxs offers no stage of manufakt.io".to_owned(),
        })?;
    let mut text = String::from("Where should this repository sync?\n\n");
    for (n, (stage, shown, builds)) in ENTRIES.iter().enumerate() {
        let mark = match (offered.iter().any(|o| o == stage), *stage == preselected) {
            (true, true) => "  (selected)",
            (true, false) => "",
            (false, _) => "  (not offered by this build)",
        };
        text.push_str(&format!("  {}) {shown} ({builds}){mark}\n", n + 1));
    }
    text.push_str(&format!("  3) Your own URL: {OWN_URL}\n\n"));
    let shown = |stage: &str| {
        ENTRIES
            .iter()
            .find(|(s, _, _)| *s == stage)
            .map_or(stage.to_owned(), |(_, shown, _)| (*shown).to_owned())
    };
    let question = format!(
        "Press Enter for {}, or type its number: ",
        shown(&preselected)
    );
    let _ = write!(ask.out, "{text}{question}");
    let _ = ask.out.flush();
    let chosen = loop {
        let Some(line) = read_line(ask.stdin) else {
            break preselected.clone();
        };
        let entry = match line.trim() {
            "" => break preselected.clone(),
            "1" => Some("staging"),
            "2" => Some("prod"),
            _ => None,
        };
        let again = match entry {
            Some(stage) if offered.iter().any(|o| o == stage) => break stage.to_owned(),
            Some(stage) => format!("{} is not offered by this build. ", shown(stage)),
            None if line.trim() == "3" => format!("{OWN_URL} "),
            None => "That is not an entry of the menu. ".to_owned(),
        };
        let _ = write!(ask.out, "{again}{question}");
        let _ = ask.out.flush();
    };
    sign_in::chosen(Path::new("."), host, Some(&chosen))
}

/// One line the person typed, without its end; `None` at the end of input.
fn read_line(stdin: &mut dyn Read) -> Option<String> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        match stdin.read(&mut byte) {
            Ok(0) | Err(_) => break,
            Ok(_) if byte[0] == b'\n' => return Some(String::from_utf8_lossy(&line).into_owned()),
            Ok(_) => line.push(byte[0]),
        }
    }
    (!line.is_empty()).then(|| String::from_utf8_lossy(&line).into_owned())
}
