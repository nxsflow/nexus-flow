//! `nxs account confirm-session` (NXS-575): on a device of the person's account, the check that an
//! agent session joined that account. Once paired, `nxs session request-pairing` shows the
//! session's account fingerprint words, numbered, in its `confirm` line. This command draws three
//! distinct positions at random at that moment (NXS-540's draw), asks the person to type the
//! session's words at those positions, and compares them with its own account. A match prints
//! `{"state": "confirmed"}`. A mismatch is `account_not_confirmed`, which tells the person to stop
//! the session and remove it from the account. Nothing is written, and nothing reports back over
//! the account: the answer is the person's, on their own device.
//!
//! Only a person at a terminal answers: without one, or with `--json`, it is `terminal_required`.
//! The screen never shows a word, and an error never repeats one.

use std::path::Path;

use nexus_flow_facade::{DataDirError, Engine, Options};
use serde::Serialize;

use crate::account_check::{self, WORDS};
use crate::block_on::block_on;
use crate::cmd::session::Ask;
use crate::error::{CliError, Kind};
use crate::output::Render;

/// What `nxs account confirm-session` prints once the words matched.
#[derive(Debug, Serialize)]
pub struct Confirmed {
    state: &'static str,
}

impl Render for Confirmed {
    fn markdown(&self) -> String {
        "The session holds your account: confirmed.\n".to_owned()
    }
}

/// Runs `nxs account confirm-session` in `dir`, asking the person through `ask`.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    ask: Ask<'_>,
) -> Result<Confirmed, CliError> {
    if !(ask.person && ask.typed) {
        return Err(CliError {
            kind: Kind::TerminalRequired,
            msg: "nxs account confirm-session asks the person for the session's words, which only a person at a terminal answers; run it in a terminal, without --json".to_owned(),
        });
    }
    let engine = block_on(Engine::open_with(dir, options()?))?;
    if engine.account_identity().is_none() {
        return Err(CliError {
            kind: Kind::NotFound,
            msg: "this device belongs to no account yet: confirm the session on a device of your account".to_owned(),
        });
    }
    let [a, b, c] = account_check::draw()?;
    let question = format!(
        "The agent session shows the words of the account it joined, numbered.\nType word {a}, word {b} and word {c} as the session shows them, separated by spaces: "
    );
    ask.out
        .write_all(question.as_bytes())
        .and_then(|()| ask.out.flush())
        .map_err(|e| CliError {
            kind: Kind::Io,
            msg: format!("the question cannot be written to the terminal: {e}"),
        })?;
    let line = crate::cmd::session::answer(ask.stdin);
    let typed: Vec<&str> = line.split_whitespace().collect();
    if typed.len() != WORDS {
        return Err(CliError {
            kind: Kind::Validation,
            msg: format!("type three words, word {a}, word {b} and word {c}, separated by spaces; nothing was confirmed: run nxs account confirm-session again"),
        });
    }
    let words = [(a, typed[0]), (b, typed[1]), (c, typed[2])];
    if engine.account_fingerprint_words_match(&words)? {
        return Ok(Confirmed { state: "confirmed" });
    }
    Err(CliError {
        kind: Kind::AccountNotConfirmed,
        msg: "the words do not match your account: the session joined another account. Do not use it: stop the session, and if you added it to this repository, remove it from your account with nxs member remove <member>; nxs member list shows its id".to_owned(),
    })
}
