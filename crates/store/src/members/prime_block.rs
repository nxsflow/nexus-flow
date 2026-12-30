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
//! counts as no block. `prime` is a mapping with the optional keys `factory`, `config`, `genesis`
//! and `goals` (each `full`, `outline`, `pointer` or `none`; RFC 0013, "`nxs prime`"), `budget`
//! (a whole number of KiB from 16 to 512), `tickets` (`next` or `own`),
//! `limit` (1 to 100, only with `tickets: next`, 7 when absent) and `topics` (one or more
//! lowercase tags), and no others. A missing `factory`, `config` or `genesis` is `full`, and a
//! missing `goals` is `outline`, so a block without them, and no block at all, prints every rule.
//!
//! **An invalid block.** Anything else, and a role file missing from the working tree, is a
//! [`RoleError`]: `nxs prime` then prints as with no block and reports the error.

use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use serde_yaml::Value;

use crate::decisions::is_topic;

/// The `limit` of `tickets: next` when the block names none, as `nxs ticket next` has.
pub const DEFAULT_LIMIT: u8 = 7;

/// A valid `prime` block.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrimeBlock {
    /// The tickets part the block chooses; `None` without `tickets`.
    pub tickets: Option<PrimeTickets>,
    /// The block's `topics`, as written; empty without `topics`.
    pub topics: Vec<String>,
    /// How the block's `factory` prints FACTORY; `None` with `none`, `full` without the key.
    pub factory: Option<PrimeMode>,
    /// How the block's `config` prints CONFIG; `None` with `none`, `full` without the key.
    pub config: Option<PrimeMode>,
    /// How the block's `genesis` prints GENESIS; `None` with `none`, `full` without the key.
    pub genesis: Option<PrimeMode>,
    /// How the block's `goals` prints the goals; `None` with `none`, `outline` without the key.
    pub goals: Option<PrimeMode>,
    /// The block's `budget` in KiB; `None` without it, for [`DEFAULT_BUDGET`].
    pub budget: Option<u16>,
}

/// The budget of `nxs prime` in KiB when the block names none (RFC 0013, "The budget").
pub const DEFAULT_BUDGET: u16 = 64;

impl Default for PrimeBlock {
    /// The block a role without one gets (RFC 0013, "`nxs prime`"): FACTORY, CONFIG and GENESIS
    /// in full, the goals as an outline, no tickets and every topic.
    fn default() -> Self {
        PrimeBlock {
            tickets: None,
            topics: Vec::new(),
            factory: Some(PrimeMode::Full),
            config: Some(PrimeMode::Full),
            genesis: Some(PrimeMode::Full),
            goals: Some(PrimeMode::Outline),
            budget: None,
        }
    }
}

/// How a `prime` block's `genesis` or `goals` prints its part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrimeMode {
    /// `full`: the part's text in full.
    Full,
    /// `outline`: a text's headings of levels 1 to 3 with their first sentence; for the goals
    /// from the spaces, the goals in focus, one line each.
    Outline,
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

/// Why a role file gave no `prime` block: `role_error` in `nxs prime`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoleError {
    /// What went wrong.
    pub code: RoleErrorCode,
    /// A message that names the file and, for a bad block, the key and what is wrong with it.
    pub message: String,
}

/// The code of a [`RoleError`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoleErrorCode {
    /// The role is missing: no role file in the working tree, or no role record in the factory
    /// space: `role_missing`.
    RoleMissing,
    /// The file's `prime` block is invalid: `invalid_prime_block`.
    InvalidPrimeBlock,
}

impl RoleErrorCode {
    /// The code as `nxs prime` prints it.
    pub fn as_str(self) -> &'static str {
        match self {
            RoleErrorCode::RoleMissing => "role_missing",
            RoleErrorCode::InvalidPrimeBlock => "invalid_prime_block",
        }
    }
}

impl fmt::Display for RoleErrorCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// The `prime` block of the role file `role_file` (such as `factory/roles/coder.md`) under the
/// repository's root `root`: `None` when the file has no block or its block has no `prime`.
pub fn read(root: &Path, role_file: &str) -> Result<Option<PrimeBlock>, RoleError> {
    match fs::read_to_string(root.join(role_file)) {
        Ok(text) => parse(role_file, &text),
        Err(e) if e.kind() == ErrorKind::NotFound => Err(RoleError {
            code: RoleErrorCode::RoleMissing,
            message: format!("the role file {role_file} is missing from the working tree"),
        }),
        Err(e) => Err(invalid(role_file, format_args!("cannot be read: {e}"))),
    }
}

/// The `prime` block of a role file's text; `file` names the file in the messages.
pub fn parse(file: &str, text: &str) -> Result<Option<PrimeBlock>, RoleError> {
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
fn prime_of(file: &str, prime: &Value) -> Result<PrimeBlock, RoleError> {
    let Value::Mapping(prime) = prime else {
        return Err(invalid(
            file,
            format_args!("prime is {}, not a mapping", kind(prime)),
        ));
    };
    for key in prime.keys() {
        match key.as_str() {
            Some(
                "factory" | "config" | "genesis" | "goals" | "budget" | "tickets" | "limit"
                | "topics",
            ) => {}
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
    let defaults = PrimeBlock::default();
    Ok(PrimeBlock {
        tickets,
        topics,
        factory: mode_of(file, prime, "factory", defaults.factory)?,
        config: mode_of(file, prime, "config", defaults.config)?,
        genesis: mode_of(file, prime, "genesis", defaults.genesis)?,
        goals: mode_of(file, prime, "goals", defaults.goals)?,
        budget: match prime.get("budget") {
            None => None,
            Some(budget) => Some(budget_of(file, budget)?),
        },
    })
}

/// The keys `prime` takes, as the messages name them.
const KEYS: &str = "factory, config, genesis, goals, budget, tickets, limit and topics";

/// A `budget`: a whole number of KiB from 16 to 512.
fn budget_of(file: &str, budget: &Value) -> Result<u16, RoleError> {
    match budget.as_u64() {
        Some(n @ 16..=512) => Ok(n as u16),
        _ => Err(invalid(
            file,
            format_args!(
                "prime.budget is {}, not a whole number of KiB from 16 to 512",
                shown(budget)
            ),
        )),
    }
}

/// The mode of `prime`'s `key`, one of the text parts: `None` with `none`, `missing` without the
/// key.
fn mode_of(
    file: &str,
    prime: &serde_yaml::Mapping,
    key: &str,
    missing: Option<PrimeMode>,
) -> Result<Option<PrimeMode>, RoleError> {
    match prime.get(key) {
        None => Ok(missing),
        Some(Value::String(s)) if s == "full" => Ok(Some(PrimeMode::Full)),
        Some(Value::String(s)) if s == "outline" => Ok(Some(PrimeMode::Outline)),
        Some(Value::String(s)) if s == "pointer" => Ok(Some(PrimeMode::Pointer)),
        Some(Value::String(s)) if s == "none" => Ok(None),
        Some(other) => Err(invalid(
            file,
            format_args!(
                "prime.{key} is {}, not full, outline, pointer or none",
                shown(other)
            ),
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
fn limit_of(file: &str, limit: &Value) -> Result<u8, RoleError> {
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
fn topics_of(file: &str, topics: &Value) -> Result<Vec<String>, RoleError> {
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
fn invalid(file: &str, what: fmt::Arguments<'_>) -> RoleError {
    RoleError {
        code: RoleErrorCode::InvalidPrimeBlock,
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
