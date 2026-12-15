//! `nxs member requests [--decline]` (RFC 0001, "Pairing through the relay"; RFC 0011, "The person
//! accepts"), through the seam's `Engine::pairing_requests`: the one command that shows and
//! answers the account's pairing requests, a new device's and a pm session's alike.
//!
//! Without a terminal, or with `--json`, it lists the open requests as a JSON array of `{kind,
//! fingerprint, posted_at, until}` and ends. In a terminal it asks for one request at a time: the
//! two fingerprint words at the positions the SDK picked, which the person reads from the new
//! device's screen or the session's conversation; with `--decline`, which request to decline. It
//! shows the fingerprint as digits and never its words (NOC-607), and prints `{member, kind,
//! fingerprint, state}` once it answered one. The SDK picks the positions anew for every list, so
//! a request is answered only in the run that listed it, and only a person at a terminal confirms
//! who joins their account: `--decline` without one is `terminal_required`.

use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use clap::Args;
use nexus_flow_facade::{
    DataDirError, Options, PairingAnswered, PairingKind, PairingRequest, PairingRequests,
};
use serde::Serialize;

use crate::block_on::block_on;
use crate::cmd::session::Ask;
use crate::error::{CliError, Kind};
use crate::manufaktio::Host;
use crate::output::Render;

/// How long the command waits for the device's sync to catch up before it lists.
const CATCH_UP: Duration = Duration::from_secs(30);

/// The arguments of `nxs member requests`.
#[derive(Debug, Args)]
pub struct RequestsArgs {
    /// Decline a request instead of accepting one; needs a terminal.
    #[arg(long)]
    decline: bool,
}

/// An open request as the list prints it.
#[derive(Debug, Serialize)]
pub struct Listed {
    kind: &'static str,
    fingerprint: String,
    posted_at: String,
    until: String,
}

/// A request this run answered.
#[derive(Debug, Serialize)]
pub struct Answered {
    member: Option<String>,
    kind: &'static str,
    fingerprint: String,
    state: &'static str,
}

/// What `nxs member requests` prints: the open requests, or the one it answered.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Printed {
    Open(Vec<Listed>),
    Answered(Answered),
}

/// Runs `nxs member requests` in `dir`, asking the person through `ask` when it may; a device
/// signed in to manufakt.io follows the requests through its stage's relay, with `host` as the
/// machine its relay function uses (NXS-516).
pub fn run(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: RequestsArgs,
    ask: Ask<'_>,
) -> Result<Printed, CliError> {
    let person = ask.person && ask.typed;
    if args.decline && !person {
        return Err(CliError {
            kind: Kind::TerminalRequired,
            msg: "nxs member requests --decline answers a pairing request, which only a person at a terminal does; without a terminal or with --json it only lists the open requests".to_owned(),
        });
    }
    let mut engine = crate::run_as::relayed_engine(dir, host, options)?;
    let requests = block_on(engine.pairing_requests(Some(CATCH_UP)))?;
    let open = requests.open();
    if !person || open.is_empty() {
        return Ok(listed(&open));
    }
    let answered = match args.decline {
        true => decline(&requests, &open, ask)?,
        false => accept(&requests, &open, ask)?,
    };
    Ok(answered.map(Printed::from).unwrap_or_else(|| listed(&open)))
}

/// Asks for the two words of each open request in turn, oldest first, and accepts the first one
/// the person answers; an empty line skips a request.
fn accept(
    requests: &PairingRequests<'_>,
    open: &[PairingRequest],
    ask: Ask<'_>,
) -> Result<Option<PairingAnswered>, CliError> {
    for request in open {
        let [first, second] = request.challenge();
        let (asker, source) = match request.kind() {
            PairingKind::Device => ("A new device", "the new device's screen"),
            PairingKind::Agent => ("A pm session", "the session's conversation"),
        };
        let question = format!(
            "{asker} asks to join your account.\n  fingerprint  {}\n  posted       {}\n  lapses       {}\nType word {first} and word {second} from {source}, separated by a space (Enter skips it): ",
            request.fingerprint(),
            request.posted_at(),
            request.until(),
        );
        let line = asked(&question, ask.stdin, ask.out)?;
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.as_slice() {
            [] => continue,
            [one, two] => {
                return Ok(Some(block_on(requests.accept(request, [one, two]))?));
            }
            _ => {
                return Err(CliError {
                    kind: Kind::Validation,
                    msg: format!("type two words, word {first} and word {second}, separated by a space; the request stays open"),
                })
            }
        }
    }
    Ok(None)
}

/// Shows the open requests, numbered, asks which one to decline, and declines it; an empty line
/// declines none.
fn decline(
    requests: &PairingRequests<'_>,
    open: &[PairingRequest],
    ask: Ask<'_>,
) -> Result<Option<PairingAnswered>, CliError> {
    let mut question = String::from("Open pairing requests:\n");
    for (n, request) in open.iter().enumerate() {
        question.push_str(&format!(
            "  {}. {}  fingerprint {}  lapses {}\n",
            n + 1,
            request.kind().as_str(),
            request.fingerprint(),
            request.until()
        ));
    }
    question.push_str("Which request do you decline? Type its number (Enter declines none): ");
    let line = asked(&question, ask.stdin, ask.out)?;
    let line = line.trim();
    if line.is_empty() {
        return Ok(None);
    }
    let request = line
        .parse::<usize>()
        .ok()
        .and_then(|n| n.checked_sub(1))
        .and_then(|i| open.get(i))
        .ok_or_else(|| CliError {
            kind: Kind::Validation,
            msg: format!(
                "{line:?} names no open request: type a number from 1 to {}",
                open.len()
            ),
        })?;
    Ok(Some(block_on(requests.decline(request))?))
}

/// Writes `question` to `out` and reads the person's answer, one line, from `stdin`.
fn asked(
    question: &str,
    stdin: &mut dyn Read,
    out: &mut dyn std::io::Write,
) -> Result<String, CliError> {
    out.write_all(question.as_bytes())
        .and_then(|()| out.flush())
        .map_err(|e| CliError {
            kind: Kind::Io,
            msg: format!("the question cannot be written to the terminal: {e}"),
        })?;
    Ok(crate::cmd::session::answer(stdin))
}

fn listed(open: &[PairingRequest]) -> Printed {
    Printed::Open(
        open.iter()
            .map(|request| Listed {
                kind: request.kind().as_str(),
                fingerprint: request.fingerprint().to_owned(),
                posted_at: request.posted_at().to_owned(),
                until: request.until().to_owned(),
            })
            .collect(),
    )
}

impl From<PairingAnswered> for Printed {
    fn from(answered: PairingAnswered) -> Self {
        Printed::Answered(Answered {
            member: answered.member,
            kind: answered.kind.as_str(),
            fingerprint: answered.fingerprint,
            state: answered.state.as_str(),
        })
    }
}

impl Render for Printed {
    fn markdown(&self) -> String {
        match self {
            Printed::Open(rows) if rows.is_empty() => "No pairing request is open.\n".to_owned(),
            Printed::Open(rows) => {
                let mut text = String::from(
                    "| kind | fingerprint | posted_at | until |\n| --- | --- | --- | --- |\n",
                );
                for row in rows {
                    text.push_str(&format!(
                        "| {} | {} | {} | {} |\n",
                        row.kind, row.fingerprint, row.posted_at, row.until
                    ));
                }
                text
            }
            Printed::Answered(answered) => format!(
                "- member {}\n- kind {}\n- fingerprint {}\n- state {}\n",
                answered
                    .member
                    .as_deref()
                    .map(|m| format!("`{m}`"))
                    .unwrap_or_else(|| "-".to_owned()),
                answered.kind,
                answered.fingerprint,
                answered.state
            ),
        }
    }
}
