//! Confirming the account after pairing (NXS-540): once `nxs sync`'s setup paired this machine
//! into the account manufakt.io's backend named, nxs draws three distinct positions of the
//! account fingerprint at random, from the operating system's random source, and shows each with
//! its word. The person types them on a device they already use, which compares them with its own
//! account, and answers here whether it confirmed them.
//!
//! The check is kept in `account-check.json` in the data directory until it is answered: the
//! account's identity and the positions drawn for it. While it waits, the machine does not reach
//! the relay. A yes removes it; a no, or a prompt the person stopped, leaves the account, as `nxs
//! device join --request --leave-account` does: the database stays on the machine untouched, and
//! nxs no longer opens it. Positions are drawn once per check and never drawn again for it.

use std::fs;
use std::path::{Path, PathBuf};

use nexus_flow_facade::{Engine, Options};
use serde::{Deserialize, Serialize};

use crate::block_on::block_on;
use crate::error::{CliError, Kind};

/// The file in the data directory that holds a check still waiting for its answer.
const FILE: &str = "account-check.json";

/// How many words the person types.
pub const WORDS: usize = 3;

/// The positions of an account fingerprint: its 32 words, counted from 1.
const POSITIONS: u8 = 32;

/// A check that waits for its answer: the account it is for, and the positions drawn for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pending {
    pub identity: String,
    pub positions: [usize; WORDS],
}

/// A word of the account fingerprint at its position, counted from 1.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Word {
    pub position: usize,
    pub word: String,
}

/// What the setup reports of the check: `confirmed`, or `pending` with the words to type on the
/// device the person already uses and the command that answers.
#[derive(Debug, Clone, Serialize)]
pub struct Check {
    pub state: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub words: Vec<Word>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub answer: Option<&'static str>,
}

impl Check {
    /// A check the person confirmed.
    pub fn confirmed() -> Check {
        Check {
            state: "confirmed",
            words: Vec::new(),
            answer: None,
        }
    }

    /// A check that waits for `nxs account confirm`.
    pub fn pending(words: Vec<Word>) -> Check {
        Check {
            state: "pending",
            words,
            answer: Some("nxs account confirm --yes|--no"),
        }
    }
}

/// Draws three distinct positions from 1 to 32, uniformly at random, from the operating system's
/// random source.
pub fn draw() -> Result<[usize; WORDS], CliError> {
    let mut drawn: Vec<usize> = Vec::with_capacity(WORDS);
    while drawn.len() < WORDS {
        let mut bytes = [0u8; 16];
        getrandom::fill(&mut bytes).map_err(|e| CliError {
            kind: Kind::Io,
            msg: format!("the operating system gave no random numbers: {e}"),
        })?;
        // 256 byte values are 8 times the 32 positions, so each position is as likely as every
        // other; a position drawn already is skipped.
        for byte in bytes {
            if drawn.len() == WORDS {
                break;
            }
            let position = usize::from(byte % POSITIONS) + 1;
            if !drawn.contains(&position) {
                drawn.push(position);
            }
        }
    }
    Ok([drawn[0], drawn[1], drawn[2]])
}

fn path(options: &Options) -> PathBuf {
    options.data.root().join(FILE)
}

fn io(what: &str, e: impl std::fmt::Display) -> CliError {
    CliError {
        kind: Kind::Io,
        msg: format!("{what}: {e}"),
    }
}

/// The check that waits on the device `options` names; `None` when none waits.
pub fn read(options: &Options) -> Result<Option<Pending>, CliError> {
    let text = match fs::read_to_string(path(options)) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(io("the waiting account check could not be read", e)),
    };
    serde_json::from_str(&text)
        .map(Some)
        .map_err(|e| io("the waiting account check could not be read", e))
}

fn write(options: &Options, pending: &Pending) -> Result<(), CliError> {
    let text = serde_json::to_string(pending).expect("a check serializes");
    fs::write(path(options), text).map_err(|e| io("the account check could not be kept", e))
}

/// Removes the check that waits, if any.
pub fn clear(options: &Options) -> Result<(), CliError> {
    match fs::remove_file(path(options)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            Err(io("the account check could not be removed", e))
        }
        _ => Ok(()),
    }
}

/// The words of `engine`'s account fingerprint at `positions`.
pub fn words(engine: &Engine, positions: &[usize; WORDS]) -> Result<Vec<Word>, CliError> {
    let all = engine.account_fingerprint_words().ok_or_else(|| CliError {
        kind: Kind::NotFound,
        msg: "this machine belongs to no account to confirm".to_owned(),
    })?;
    Ok(positions
        .iter()
        .map(|&position| Word {
            position,
            word: all[position - 1].clone(),
        })
        .collect())
}

/// Starts the check for the account the device in `dir` and `options` was just paired into:
/// draws the positions, keeps them until the check is answered, and gives the words to type.
pub fn start(dir: &Path, options: &Options) -> Result<Vec<Word>, CliError> {
    let engine = block_on(Engine::open_with(dir, options.clone()))?;
    let identity = engine.account_identity().ok_or_else(|| CliError {
        kind: Kind::NotFound,
        msg: "this machine belongs to no account to confirm".to_owned(),
    })?;
    let positions = draw()?;
    write(
        options,
        &Pending {
            identity,
            positions,
        },
    )?;
    words(&engine, &positions)
}

/// Leaves the account the check was for, on the device in `dir` and `options`, and gives the
/// error that says so: `how` says what the person did.
pub fn leave(dir: &Path, options: &Options, how: &str) -> CliError {
    let left = block_on(Engine::device_join_leave_account_with(dir, options.clone()));
    if let Err(e) = left {
        return CliError {
            kind: Kind::AccountNotConfirmed,
            msg: format!("{how}, but nxs could not leave the account it paired into ({e}): do not use this machine with it; run nxs device join --request --leave-account"),
        };
    }
    let _ = clear(options);
    CliError {
        kind: Kind::AccountNotConfirmed,
        msg: format!("{how}, so this machine left the account it paired into: nxs no longer opens it, and nothing of it syncs. To start over, run nxs sign-out, then nxs sync"),
    }
}

/// Refuses while a check waits on the device `options` names: the machine does not reach the
/// relay before the person confirmed its account.
pub fn refuse_while_pending(options: &Options) -> Result<(), CliError> {
    match read(options)? {
        None => Ok(()),
        Some(pending) => Err(CliError {
            kind: Kind::AccountNotConfirmed,
            msg: format!(
                "this machine's account is not confirmed yet, so it does not sync: type the words at positions {} on a device you already use, then run nxs account confirm --yes if it confirmed them, or nxs account confirm --no if it did not",
                pending
                    .positions
                    .iter()
                    .map(usize::to_string)
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }),
    }
}

/// The lines that show the words to type on the device the person already uses.
pub fn shown(words: &[Word]) -> Vec<String> {
    let mut lines = vec!["Confirm your account on a device you already use: your phone, or manufakt.io in a browser that is a device of your account. Type these words there:".to_owned()];
    for word in words {
        lines.push(format!("  word {}: {}", word.position, word.word));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_distinct_positions_from_1_to_32_are_drawn() {
        for _ in 0..500 {
            let drawn = draw().unwrap();
            assert!(drawn.iter().all(|p| (1..=32).contains(p)), "{drawn:?}");
            assert!(
                drawn[0] != drawn[1] && drawn[0] != drawn[2] && drawn[1] != drawn[2],
                "{drawn:?}"
            );
        }
    }

    #[test]
    fn the_positions_are_drawn_anew_each_time_and_reach_every_position() {
        let mut seen = [false; 32];
        let mut draws = std::collections::HashSet::new();
        for _ in 0..2000 {
            let drawn = draw().unwrap();
            for p in drawn {
                seen[p - 1] = true;
            }
            draws.insert(drawn);
        }
        assert!(seen.iter().all(|s| *s), "a position was never drawn");
        assert!(draws.len() > 1000, "the same positions keep coming");
    }
}
