//! `nxs member requests [--decline]` (RFC 0001, "Pairing through the relay"; RFC 0011, "The person
//! accepts"), through the seam's `Engine::pairing_requests`: the one command that shows and
//! answers the account's pairing requests, a new device's and a pm session's alike.
//!
//! Without a terminal, or with `--json`, it lists the open requests as a JSON array of `{kind,
//! member, posted_at, until}` and ends. In a terminal it offers one request at a time: on Enter it
//! challenges it, which draws two positions (NoCentralDB 0.7, NXS-578); the new device's screen or
//! the session's conversation then shows its two words at them, and the person types them here. A
//! wrong word names its position and the tries left, and the person types the two words again; the
//! third pair that does not match declines the request (`pairing_declined`). With `--decline`, it
//! asks which request to decline, also before it was challenged. It prints `{member, kind, state}`
//! once it answered one, and `spaces` once it accepted a pm session into its spaces: where the
//! working tree has `factory/roles/pm.md`, the accept adds the session as `nxs member add --role pm`
//! adds it from its invitation, with its records, and creates its ad-hoc space before the request
//! is challenged (RFC 0011, "pm joins its spaces"; RFC 0012; NoCentralDB NOC-1004). Only the device that challenged a request may answer it, so a request is
//! answered only in the run that challenged it, and only a person at a terminal confirms who joins
//! their account: `--decline` without one is `terminal_required`.

use std::io::Read;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use clap::Args;
use nexus_flow_facade::{
    DataDirError, Options, PairingAnswered, PairingKind, PairingRequest, PairingRequests,
    PairingRequestsError,
};
use serde::Serialize;

use crate::block_on::block_on;
use crate::cmd::session::Ask;
use crate::cmd::sync::Refused;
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
    member: String,
    posted_at: String,
    until: String,
}

/// A request this run answered.
#[derive(Debug, Serialize)]
pub struct Answered {
    member: String,
    kind: &'static str,
    state: &'static str,
    /// The spaces the accept added a pm session to, in order; left out when none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    spaces: Vec<String>,
    /// This device's changes of the pairing that the relay had not confirmed yet when the command
    /// ended; 0 once it confirmed them all. Above 0, the new device gets its spaces only once this
    /// device syncs again, so run `nxs sync` here before closing it (NXS-686).
    unconfirmed: u64,
    /// The spaces whose changes of the pairing the relay refused, as `nxs sync` reports them; left
    /// out when none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    refused: Vec<Refused>,
}

/// The line `nxs member requests` adds when the relay had not confirmed the pairing's changes.
pub const NOT_CONFIRMED: &str = "run `nxs sync` on this device before closing it: the relay has not confirmed the pairing's changes yet, and the new device gets its spaces only once they reach it";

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

/// Offers each open request in turn, oldest first: Enter challenges it and asks for the two words
/// the asking side then shows, `s` skips it. Accepts the first one the person answers; a wrong
/// word asks again, until the third wrong pair declines the request.
fn accept(
    requests: &PairingRequests<'_>,
    open: &[PairingRequest],
    ask: Ask<'_>,
) -> Result<Option<PairingAnswered>, CliError> {
    for request in open {
        let (asker, source) = match request.kind() {
            PairingKind::Device => ("A new device", "the new device's screen"),
            PairingKind::Agent => ("A pm session", "the session's conversation"),
        };
        let question = format!(
            "{asker} asks to join your account.\n  member  {}\n  posted  {}\n  lapses  {}\nPress Enter to answer it, or type s to skip it: ",
            request.member(),
            request.posted_at(),
            request.until(),
        );
        if !asked(&question, ask.stdin, ask.out)?.trim().is_empty() {
            continue;
        }
        block_on(requests.prepare(request))?;
        let [first, second] = block_on(request.challenge())?;
        let mut question = format!(
            "The request is challenged. Type word {first} and word {second} from {source}, separated by a space: "
        );
        loop {
            let line = asked(&question, ask.stdin, ask.out)?;
            let words: Vec<&str> = line.split_whitespace().collect();
            let [one, two] = words.as_slice() else {
                return Err(CliError {
                    kind: Kind::Validation,
                    msg: format!("type two words, word {first} and word {second}, separated by a space; the request stays open until it lapses, and only this run could answer it"),
                });
            };
            match block_on(requests.accept(request, [one, two])) {
                Err(PairingRequestsError::WrongWord {
                    position,
                    tries_left,
                    ..
                }) => {
                    let which = position
                        .map(|p| format!("Word {p} does not match"))
                        .unwrap_or_else(|| "A word does not match".to_owned());
                    question = format!(
                        "{which}; {tries_left} {} left. Type word {first} and word {second} from {source} again: ",
                        if tries_left == 1 { "try" } else { "tries" },
                    );
                }
                answered => return Ok(Some(answered?)),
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
            "  {}. {}  member {}  lapses {}\n",
            n + 1,
            request.kind().as_str(),
            request.member(),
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
    out.write_all(crate::output::terminal_safe(question).as_bytes())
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
                member: request.member().to_owned(),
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
            state: answered.state.as_str(),
            spaces: answered.spaces.iter().map(ToString::to_string).collect(),
            unconfirmed: answered.confirmation.unconfirmed,
            refused: answered
                .confirmation
                .refused
                .into_iter()
                .map(Refused::from)
                .collect(),
        })
    }
}

impl Render for Printed {
    fn markdown(&self) -> String {
        match self {
            Printed::Open(rows) if rows.is_empty() => "No pairing request is open.\n".to_owned(),
            Printed::Open(rows) => {
                let mut text = String::from(
                    "| kind | member | posted_at | until |\n| --- | --- | --- | --- |\n",
                );
                for row in rows {
                    text.push_str(&format!(
                        "| {} | `{}` | {} | {} |\n",
                        row.kind, row.member, row.posted_at, row.until
                    ));
                }
                text
            }
            Printed::Answered(answered) => {
                let mut text = format!(
                    "- member `{}`\n- kind {}\n- state {}\n",
                    answered.member, answered.kind, answered.state
                );
                if !answered.spaces.is_empty() {
                    let spaces: Vec<String> =
                        answered.spaces.iter().map(|s| format!("`{s}`")).collect();
                    text.push_str(&format!("- spaces {}\n", spaces.join(", ")));
                }
                for refused in &answered.refused {
                    text.push_str(&format!("- {}\n", refused.markdown()));
                }
                if answered.unconfirmed > 0 {
                    text.push_str(&format!("\n{NOT_CONFIRMED}\n"));
                }
                text
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use nexus_flow_facade::{
        AnswerState, PairingAnswered, PairingConfirmation, PairingKind, SpaceId, SpaceRefused,
    };

    use super::{Printed, NOT_CONFIRMED};
    use crate::output::Render;

    const MEMBER: &str = "3e0d00000000000000000000000000000000000000000000000000000000009a";
    const SPACE: &str = "0123456789abcdef0123456789abcdef";

    fn paired(confirmation: PairingConfirmation) -> Printed {
        Printed::from(PairingAnswered {
            member: MEMBER.to_owned(),
            kind: PairingKind::Device,
            state: AnswerState::Paired,
            spaces: Vec::new(),
            confirmation,
        })
    }

    #[test]
    fn a_pairing_the_relay_confirmed_prints_no_hint_and_unconfirmed_0() {
        let printed = paired(PairingConfirmation::default());
        assert!(!printed.markdown().contains(NOT_CONFIRMED));
        let json = serde_json::to_value(&printed).unwrap();
        assert_eq!(json["unconfirmed"], 0, "{json}");
        assert!(json.get("refused").is_none(), "{json}");
    }

    #[test]
    fn a_pairing_with_changes_not_confirmed_yet_says_to_run_nxs_sync_and_counts_them() {
        let printed = paired(PairingConfirmation {
            unconfirmed: 3,
            refused: Vec::new(),
        });
        let markdown = printed.markdown();
        assert!(
            markdown.ends_with(&format!("\n{NOT_CONFIRMED}\n")),
            "{markdown}"
        );
        assert!(NOT_CONFIRMED.starts_with("run `nxs sync` on this device before closing it"));
        assert_eq!(serde_json::to_value(&printed).unwrap()["unconfirmed"], 3);
    }

    #[test]
    fn changes_of_a_pairing_the_relay_refused_are_named_as_nxs_sync_names_them() {
        let printed = paired(PairingConfirmation {
            unconfirmed: 0,
            refused: vec![SpaceRefused {
                space: SPACE.parse::<SpaceId>().unwrap(),
                code: "not_a_member".to_owned(),
                changes: 2,
            }],
        });
        let markdown = printed.markdown();
        assert!(
            markdown.contains(&format!(
                "- space `{SPACE}`: the relay refused 2 changes, first with `not_a_member`; they stay on this device\n"
            )),
            "{markdown}"
        );
        assert!(!markdown.contains(NOT_CONFIRMED));
        let json = serde_json::to_value(&printed).unwrap();
        assert_eq!(json["refused"][0]["code"], "not_a_member", "{json}");
        assert_eq!(json["refused"][0]["changes"], 2, "{json}");
    }
}
