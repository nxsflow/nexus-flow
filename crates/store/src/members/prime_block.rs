//! The role file's `prime` block (RFC 0003, "`nxs prime`"): the front matter of
//! `factory/roles/<role>.md` in the working tree, read only at its key `prime`, which chooses the
//! genesis part, the goals part, the tickets part and the topics of the decisions part of
//! `nxs prime`. It is the one place
//! nexus-flow reads inside the factory's files (RFC 0006, "The factory's files").
//!
//! **Where the block is.** The file's first line is exactly `---`, and the block ends at the next
//! line that is exactly `---`. A file whose first line is anything else has no block.
//!
//! **What it holds.** A YAML mapping; only its key `prime` is read, and a block without `prime`
//! counts as no block. `prime` is a mapping with the optional keys `genesis` and `goals` (each
//! `full`, `pointer` or `none`, where `none` is as if the key were absent), `tickets` (`next` or `own`),
//! `limit` (1 to 100, only with `tickets: next`, 7 when absent) and `topics` (one or more
//! lowercase tags), and no others.
//!
//! **An invalid block.** Anything else, and a role file missing from the working tree, is a
//! [`RoleFileError`]: `nxs prime` then prints as with no block and reports the error.

use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde_yaml::Value;

use crate::decisions::is_topic;

/// The `limit` of `tickets: next` when the block names none, as `nxs ticket next` has.
pub const DEFAULT_LIMIT: u8 = 7;

/// A valid `prime` block.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrimeBlock {
    /// The tickets part the block chooses; `None` without `tickets`.
    pub tickets: Option<PrimeTickets>,
    /// The block's `topics`, as written; empty without `topics`.
    pub topics: Vec<String>,
    /// How the block's `genesis` prints `factory/GENESIS.md`; `None` with `none` or without it.
    pub genesis: Option<PrimeMode>,
    /// How the block's `goals` prints the goals in focus; `None` with `none` or without it.
    pub goals: Option<PrimeMode>,
}

/// How a `prime` block's `genesis` or `goals` prints its part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimeMode {
    /// `full`: the part's text in full.
    Full,
    /// `pointer`: one line naming where the session reads it.
    Pointer,
}

/// The tickets part a `prime` block chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimeTickets {
    /// `tickets: next`: the open tickets, as `nxs ticket next --limit <limit>` prints them.
    Next {
        /// The block's `limit`, or [`DEFAULT_LIMIT`].
        limit: u8,
    },
    /// `tickets: own`: the session's ticket, as `nxs ticket show` prints it.
    Own,
}

/// Why a role file gave no `prime` block: `role_file_error` in `nxs prime`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleFileError {
    /// What went wrong.
    pub code: RoleFileErrorCode,
    /// A message that names the file and, for a bad block, the key and what is wrong with it.
    pub message: String,
}

/// The code of a [`RoleFileError`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleFileErrorCode {
    /// The role file is missing from the working tree: `role_file_missing`.
    RoleFileMissing,
    /// The file's `prime` block is invalid: `invalid_prime_block`.
    InvalidPrimeBlock,
}

impl RoleFileErrorCode {
    /// The code as `nxs prime` prints it.
    pub fn as_str(self) -> &'static str {
        match self {
            RoleFileErrorCode::RoleFileMissing => "role_file_missing",
            RoleFileErrorCode::InvalidPrimeBlock => "invalid_prime_block",
        }
    }
}

impl fmt::Display for RoleFileErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The `prime` block of the role file `role_file` (such as `factory/roles/coder.md`) under the
/// repository's root `root`: `None` when the file has no block or its block has no `prime`.
pub fn read(root: &Path, role_file: &str) -> Result<Option<PrimeBlock>, RoleFileError> {
    match fs::read_to_string(root.join(role_file)) {
        Ok(text) => parse(role_file, &text),
        Err(e) if e.kind() == ErrorKind::NotFound => Err(RoleFileError {
            code: RoleFileErrorCode::RoleFileMissing,
            message: format!("the role file {role_file} is missing from the working tree"),
        }),
        Err(e) => Err(invalid(role_file, format_args!("cannot be read: {e}"))),
    }
}

/// The `prime` block of a role file's text; `file` names the file in the messages.
pub fn parse(file: &str, text: &str) -> Result<Option<PrimeBlock>, RoleFileError> {
    let Some(front) = front_matter(text) else {
        return Ok(None);
    };
    let Some(front) = front else {
        return Err(invalid(
            file,
            format_args!("its front matter has no closing line ---"),
        ));
    };
    let value: Value = serde_yaml::from_str(&front).map_err(|e| {
        invalid(
            file,
            format_args!("its front matter is not valid YAML: {e}"),
        )
    })?;
    let mapping = match value {
        Value::Null => return Ok(None),
        Value::Mapping(mapping) => mapping,
        _ => {
            return Err(invalid(
                file,
                format_args!("its front matter is not a YAML mapping"),
            ))
        }
    };
    let Some(prime) = mapping.get("prime") else {
        return Ok(None);
    };
    prime_of(file, prime).map(Some)
}

/// The lines between the first line `---` and the next: `None` when the first line is not
/// `---`, `Some(None)` when no line closes the block.
fn front_matter(text: &str) -> Option<Option<String>> {
    let mut lines = text.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l));
    if lines.next() != Some("---") {
        return None;
    }
    let mut front = String::new();
    for line in lines {
        if line == "---" {
            return Some(Some(front));
        }
        front.push_str(line);
        front.push('\n');
    }
    Some(None)
}

/// The block `prime` holds, after every check.
fn prime_of(file: &str, prime: &Value) -> Result<PrimeBlock, RoleFileError> {
    let Value::Mapping(prime) = prime else {
        return Err(invalid(
            file,
            format_args!("prime is {}, not a mapping", kind(prime)),
        ));
    };
    for key in prime.keys() {
        match key.as_str() {
            Some("genesis" | "goals" | "tickets" | "limit" | "topics") => {}
            Some(key) => {
                return Err(invalid(
                    file,
                    format_args!("prime.{key} is not a key of prime: it takes {KEYS}"),
                ))
            }
            None => {
                return Err(invalid(
                    file,
                    format_args!(
                        "prime has a key that is {}, not a name: it takes {KEYS}",
                        kind(key)
                    ),
                ))
            }
        }
    }
    let tickets = match prime.get("tickets") {
        None => None,
        Some(Value::String(s)) if s == "next" => Some(Tickets::Next),
        Some(Value::String(s)) if s == "own" => Some(Tickets::Own),
        Some(other) => {
            return Err(invalid(
                file,
                format_args!("prime.tickets is {}, not next or own", shown(other)),
            ))
        }
    };
    let limit = match prime.get("limit") {
        None => None,
        Some(limit) => Some(limit_of(file, limit)?),
    };
    let tickets = match (tickets, limit) {
        (None, None) => None,
        (Some(Tickets::Own), None) => Some(PrimeTickets::Own),
        (Some(Tickets::Next), limit) => Some(PrimeTickets::Next {
            limit: limit.unwrap_or(DEFAULT_LIMIT),
        }),
        (Some(Tickets::Own), Some(_)) => {
            return Err(invalid(
                file,
                format_args!(
                    "prime.limit is given with tickets: own; it is allowed only with tickets: next"
                ),
            ))
        }
        (None, Some(_)) => {
            return Err(invalid(
                file,
                format_args!(
                    "prime.limit is given without tickets; it is allowed only with tickets: next"
                ),
            ))
        }
    };
    let topics = match prime.get("topics") {
        None => Vec::new(),
        Some(topics) => topics_of(file, topics)?,
    };
    let genesis = mode_of(file, prime, "genesis")?;
    let goals = mode_of(file, prime, "goals")?;
    Ok(PrimeBlock {
        tickets,
        topics,
        genesis,
        goals,
    })
}

/// The keys `prime` takes, as the messages name them.
const KEYS: &str = "genesis, goals, tickets, limit and topics";

/// The mode of `prime`'s `key`, `genesis` or `goals`: `None` with `none` or without the key.
fn mode_of(
    file: &str,
    prime: &serde_yaml::Mapping,
    key: &str,
) -> Result<Option<PrimeMode>, RoleFileError> {
    match prime.get(key) {
        None => Ok(None),
        Some(Value::String(s)) if s == "full" => Ok(Some(PrimeMode::Full)),
        Some(Value::String(s)) if s == "pointer" => Ok(Some(PrimeMode::Pointer)),
        Some(Value::String(s)) if s == "none" => Ok(None),
        Some(other) => Err(invalid(
            file,
            format_args!("prime.{key} is {}, not full, pointer or none", shown(other)),
        )),
    }
}

/// The two values of `tickets`.
#[derive(Clone, Copy)]
enum Tickets {
    Next,
    Own,
}

/// A `limit`: a whole number from 1 to 100.
fn limit_of(file: &str, limit: &Value) -> Result<u8, RoleFileError> {
    match limit.as_u64() {
        Some(n @ 1..=100) => Ok(n as u8),
        _ => Err(invalid(
            file,
            format_args!(
                "prime.limit is {}, not a whole number from 1 to 100",
                shown(limit)
            ),
        )),
    }
}

/// `topics`: a list of one or more lowercase tags.
fn topics_of(file: &str, topics: &Value) -> Result<Vec<String>, RoleFileError> {
    let Value::Sequence(list) = topics else {
        return Err(invalid(
            file,
            format_args!("prime.topics is {}, not a list of topics", shown(topics)),
        ));
    };
    if list.is_empty() {
        return Err(invalid(
            file,
            format_args!("prime.topics is an empty list; it names one or more topics"),
        ));
    }
    list.iter()
        .map(|topic| match topic.as_str() {
            Some(text) if is_topic(text) => Ok(text.to_owned()),
            _ => Err(invalid(
                file,
                format_args!(
                    "prime.topics holds {}, which is not a topic: one is a lowercase tag of letters, digits and -, starting with a letter or a digit",
                    shown(topic)
                ),
            )),
        })
        .collect()
}

/// An `invalid_prime_block` error for `file`.
fn invalid(file: &str, what: fmt::Arguments<'_>) -> RoleFileError {
    RoleFileError {
        code: RoleFileErrorCode::InvalidPrimeBlock,
        message: format!("the prime block of {file} is invalid: {what}"),
    }
}

/// A value as a message shows it: a scalar as written, else its kind.
fn shown(value: &Value) -> String {
    match value {
        Value::String(s) => format!("{s:?}"),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        other => kind(other).to_owned(),
    }
}

/// What kind of YAML value `value` is.
fn kind(value: &Value) -> &'static str {
    match value {
        Value::Null => "empty",
        Value::Bool(_) => "a boolean",
        Value::Number(_) => "a number",
        Value::String(_) => "a string",
        Value::Sequence(_) => "a list",
        Value::Mapping(_) => "a mapping",
        Value::Tagged(_) => "a tagged value",
    }
}
