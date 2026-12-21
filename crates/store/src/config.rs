//! `nexus-flow.toml` (RFC 0001, "Creating and finding a space"): the committed file at the
//! repository's root that names the repository's space, its coordination space if any, and the
//! team's base branch. It holds no secret: a space id grants nothing.
//!
//! ```toml
//! format = 1
//!
//! [space]
//! repository = "<NoCentralDB space id>"
//! coordination = "<NoCentralDB space id>"   # optional
//!
//! [git]
//! base = "main"                             # optional, main when unset
//!
//! [sync]
//! stage = "staging"                         # optional; the manufakt.io stage (RFC 0012)
//! account = "<64 lowercase hex digits>"      # optional; the person's account (NXS-575)
//! ```
//!
//! Only format 1 is read: another format is refused, never guessed at, and so is a key format 1
//! does not know. Writing creates the file and never overwrites one that is already there; the
//! sync setup appends `[sync] stage` to a file that names no stage, and never changes one it names
//! (RFC 0012, "Where the choice is stored"). `[sync] account` is the identity of the person's
//! account, which the owner commits so that an agent session seals its pairing request to that
//! account only (NXS-575); the desktop sync setup adds it to a file that names none, and never
//! changes one it names (NXS-588).

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use toml::{Table, Value};

use crate::repo_root::{RepoRoot, FILE_NAME};

/// The one format this module reads and writes.
const FORMAT: i64 = 1;

/// The base branch when `[git] base` is unset.
const DEFAULT_BASE: &str = "main";

/// The comment the written file opens with.
const HEADER: &str = "# nexus-flow.toml, committed. Holds no secret: a space id grants nothing.";

/// What the file is wrong about, or why it was not written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Problem {
    /// The text is not TOML.
    Syntax { message: String },
    /// `format` is not 1; `found` is its value as written.
    UnsupportedFormat { found: String },
    /// A required key is missing.
    Missing { key: &'static str },
    /// A space id or the base branch is an empty string.
    Empty { key: &'static str },
    /// A key that holds a string holds something else.
    NotAString { key: &'static str },
    /// An account identity that is not 64 lowercase hex digits.
    NotAnIdentity { key: &'static str },
    /// `space`, `git` or `sync` is not a table.
    NotATable { key: &'static str },
    /// A key format 1 does not know.
    UnknownKey { key: String },
    /// Writing found a file that already names this repository space.
    AlreadyNamesSpace { repository: String },
    /// Writing found a file that names no repository space.
    AlreadyExists,
    /// The file could not be read or written.
    Io {
        kind: io::ErrorKind,
        message: String,
    },
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Problem::Syntax { message } => write!(f, "not valid TOML: {message}"),
            Problem::UnsupportedFormat { found } => write!(
                f,
                "format {found} is not one this nxs reads; it reads format {FORMAT}"
            ),
            Problem::Missing { key } => write!(f, "{key} is missing"),
            Problem::Empty { key } => write!(f, "{key} is empty"),
            Problem::NotAString { key } => write!(f, "{key} must be a string"),
            Problem::NotAnIdentity { key } => write!(
                f,
                "{key} must be an account identity, 64 lowercase hex digits, as nxs account identity prints it"
            ),
            Problem::NotATable { key } => write!(f, "{key} must be a table"),
            Problem::UnknownKey { key } => {
                write!(f, "{key} is not a key of format {FORMAT}")
            }
            Problem::AlreadyNamesSpace { repository } => write!(
                f,
                "already names the repository space {repository}; nxs never overwrites it"
            ),
            Problem::AlreadyExists => write!(f, "already exists; nxs never overwrites it"),
            Problem::Io { message, .. } => f.write_str(message),
        }
    }
}

/// A problem with one `nexus-flow.toml`, naming the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfigError {
    pub file: PathBuf,
    pub problem: Problem,
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file.display(), self.problem)
    }
}

impl std::error::Error for ConfigError {}

/// What [`Config::write_account`] found and did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountWrite {
    /// The file named no account, and now names the one given.
    Written,
    /// The file names the account given already; nothing changed.
    Same,
    /// The file names another account; nothing changed.
    Other,
}

/// The contents of `nexus-flow.toml`, format 1.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// The repository space's id.
    pub repository: String,
    /// The coordination space's id, once the repository has joined one.
    pub coordination: Option<String>,
    /// The team's base branch, which "on main" is checked against.
    pub base: String,
    /// The manufakt.io stage the repository's members sign in to, such as `staging`; a stage name,
    /// never a URL (RFC 0012, "Where the choice is stored").
    pub stage: Option<String>,
    /// The identity of the person's account, 64 lowercase hex digits, which an agent session
    /// seals its pairing request to (NXS-575).
    pub account: Option<String>,
}

impl Config {
    /// A file that names only the repository space, with the default base branch.
    pub fn new(repository: impl Into<String>) -> Self {
        Config {
            repository: repository.into(),
            coordination: None,
            base: DEFAULT_BASE.to_owned(),
            stage: None,
            account: None,
        }
    }

    /// Parses the text of the file at `file`, which every error names.
    pub fn parse(text: &str, file: &Path) -> Result<Self, ConfigError> {
        let error = |problem| ConfigError {
            file: file.to_path_buf(),
            problem,
        };
        let table: Table = text.parse().map_err(|e: toml::de::Error| {
            error(Problem::Syntax {
                message: e.message().to_owned(),
            })
        })?;
        Self::from_table(&table).map_err(error)
    }

    /// Reads the root's `nexus-flow.toml`.
    pub fn read(root: &RepoRoot) -> Result<Self, ConfigError> {
        let file = root.config_file();
        let text = fs::read_to_string(&file).map_err(|e| ConfigError {
            file: file.clone(),
            problem: io_problem(&e),
        })?;
        Self::parse(&text, &file)
    }

    /// The file's text, format 1. A coordination space that is unset is left out.
    pub fn to_toml(&self) -> String {
        let quote = |s: &str| Value::String(s.to_owned()).to_string();
        let mut text = format!(
            "{HEADER}\nformat = {FORMAT}\n\n[space]\nrepository = {}\n",
            quote(&self.repository)
        );
        if let Some(coordination) = &self.coordination {
            text.push_str(&format!("coordination = {}\n", quote(coordination)));
        }
        text.push_str(&format!("\n[git]\nbase = {}\n", quote(&self.base)));
        if self.stage.is_some() || self.account.is_some() {
            text.push_str("\n[sync]\n");
        }
        if let Some(stage) = &self.stage {
            text.push_str(&format!("stage = {}\n", quote(stage)));
        }
        if let Some(account) = &self.account {
            text.push_str(&format!("account = {}\n", quote(account)));
        }
        text
    }

    /// Adds `[sync] stage = <stage>` to the root's `nexus-flow.toml` when it names no stage yet,
    /// into its `[sync]` table when it has one and in a new table at its end otherwise, leaving
    /// every byte already there as it was; whether it wrote. A stage the file names
    /// already is never overwritten, whichever it is (GENESIS.md: never overwrite a team's
    /// configuration).
    pub fn write_stage(root: &RepoRoot, stage: &str) -> Result<bool, ConfigError> {
        let file = root.config_file();
        let error = |problem| ConfigError {
            file: file.clone(),
            problem,
        };
        let text = fs::read_to_string(&file).map_err(|e| error(io_problem(&e)))?;
        let config = Self::parse(&text, &file)?;
        if config.stage.is_some() {
            return Ok(false);
        }
        let edited = with_sync_key(&text, "stage", stage);
        let expected = Config {
            stage: Some(stage.to_owned()),
            ..config
        };
        if Self::parse(&edited, &file).ok() != Some(expected) {
            return Err(error(Problem::UnknownKey {
                key: "sync".to_owned(),
            }));
        }
        fs::write(&file, edited).map_err(|e| error(io_problem(&e)))?;
        Ok(true)
    }

    /// Adds `[sync] account = <account>` to the root's `nexus-flow.toml` when it names no account
    /// yet, into its `[sync]` table when it has one and in a new table at its end otherwise,
    /// leaving every byte already there as it was (NXS-588). An account the file names already is
    /// never overwritten: [`AccountWrite::Same`] when it is `account`, [`AccountWrite::Other`]
    /// when it is another.
    pub fn write_account(root: &RepoRoot, account: &str) -> Result<AccountWrite, ConfigError> {
        let file = root.config_file();
        let error = |problem| ConfigError {
            file: file.clone(),
            problem,
        };
        let text = fs::read_to_string(&file).map_err(|e| error(io_problem(&e)))?;
        let config = Self::parse(&text, &file)?;
        match config.account.as_deref() {
            Some(named) if named == account => return Ok(AccountWrite::Same),
            Some(_) => return Ok(AccountWrite::Other),
            None => {}
        }
        let edited = with_sync_key(&text, "account", account);
        let expected = Config {
            account: Some(account.to_owned()),
            ..config
        };
        if Self::parse(&edited, &file).ok() != Some(expected) {
            return Err(error(Problem::UnknownKey {
                key: "sync".to_owned(),
            }));
        }
        fs::write(&file, edited).map_err(|e| error(io_problem(&e)))?;
        Ok(AccountWrite::Written)
    }

    /// Writes `new` as the repository space into the root's `nexus-flow.toml` in place of `old`,
    /// leaving every other byte as it was (RFC 0012, "When the device already holds an account").
    /// A file that does not name `old` alone as its repository space is left as it was, and refused
    /// as one that already names a space, which nxs never overwrites.
    pub fn write_repository(root: &RepoRoot, old: &str, new: &str) -> Result<(), ConfigError> {
        let file = root.config_file();
        let error = |problem| ConfigError {
            file: file.clone(),
            problem,
        };
        let text = fs::read_to_string(&file).map_err(|e| error(io_problem(&e)))?;
        let config = Self::parse(&text, &file)?;
        let quote = |s: &str| Value::String(s.to_owned()).to_string();
        let expected = Config {
            repository: new.to_owned(),
            ..config.clone()
        };
        let edited = text.replacen(&quote(old), &quote(new), 1);
        if config.repository != old
            || text.matches(&quote(old)).count() != 1
            || Self::parse(&edited, &file).ok() != Some(expected)
        {
            return Err(error(Problem::AlreadyNamesSpace {
                repository: config.repository,
            }));
        }
        fs::write(&file, edited).map_err(|e| error(io_problem(&e)))
    }

    /// Writes `nexus-flow.toml` into `dir`, which must not hold one yet. A file that is already
    /// there is left byte for byte as it was, and the error says whether it names a repository
    /// space.
    pub fn write_new(&self, dir: &Path) -> Result<(), ConfigError> {
        let file = dir.join(FILE_NAME);
        let error = |problem| ConfigError {
            file: file.clone(),
            problem,
        };
        let mut out = match OpenOptions::new().write(true).create_new(true).open(&file) {
            Ok(out) => out,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {
                return Err(error(existing_problem(&file)));
            }
            Err(e) => return Err(error(io_problem(&e))),
        };
        out.write_all(self.to_toml().as_bytes())
            .and_then(|()| out.sync_all())
            .map_err(|e| error(io_problem(&e)))
    }

    fn from_table(table: &Table) -> Result<Self, Problem> {
        // The format is checked first, so that a future format is refused as such and not for
        // a key format 1 does not know.
        match table.get("format") {
            None => return Err(Problem::Missing { key: "format" }),
            Some(Value::Integer(FORMAT)) => {}
            Some(other) => {
                return Err(Problem::UnsupportedFormat {
                    found: other.to_string(),
                })
            }
        }
        only_keys(table, "", &["format", "space", "git", "sync"])?;
        let space = subtable(table, "space")?;
        let git = subtable(table, "git")?;
        let sync = subtable(table, "sync")?;
        if let Some(sync) = sync {
            only_keys(sync, "sync.", &["stage", "account"])?;
        }
        if let Some(space) = space {
            only_keys(space, "space.", &["repository", "coordination"])?;
        }
        if let Some(git) = git {
            only_keys(git, "git.", &["base"])?;
        }

        let repository =
            string(space, "repository", "space.repository")?.ok_or(Problem::Missing {
                key: "space.repository",
            })?;
        let coordination = string(space, "coordination", "space.coordination")?;
        let base = string(git, "base", "git.base")?.unwrap_or_else(|| DEFAULT_BASE.to_owned());
        let stage = string(sync, "stage", "sync.stage")?;
        let account = string(sync, "account", "sync.account")?;
        if let Some(account) = &account {
            let hex = |c: char| c.is_ascii_digit() || ('a'..='f').contains(&c);
            if account.len() != 64 || !account.chars().all(hex) {
                return Err(Problem::NotAnIdentity {
                    key: "sync.account",
                });
            }
        }
        Ok(Config {
            repository,
            coordination,
            base,
            stage,
            account,
        })
    }
}

/// Refuses the first key of `table` that is not in `known`; `prefix` places it in the file.
/// `text` with `<key> = <value>` added to its `[sync]` table: after the table's last line that
/// holds more than a comment when it has one, in a new table at its end otherwise. No other byte
/// changes; the caller checks that the result reads as the key added and nothing else.
fn with_sync_key(text: &str, key: &str, value: &str) -> String {
    let line = format!("{key} = {}\n", Value::String(value.to_owned()));
    let code = |line: &str| line.split('#').next().unwrap_or_default().trim().to_owned();
    let mut start = 0;
    let mut last = None;
    for current in text.split_inclusive('\n') {
        let end = start + current.len();
        let code = code(current);
        match &last {
            None if code == "[sync]" => last = Some(end),
            Some(_) if code.starts_with('[') => break,
            Some(_) if !code.is_empty() => last = Some(end),
            _ => {}
        }
        start = end;
    }
    match last {
        Some(end) if text[..end].ends_with('\n') => {
            format!("{}{line}{}", &text[..end], &text[end..])
        }
        Some(end) => format!("{}\n{line}{}", &text[..end], &text[end..]),
        None => {
            let separator = match text.ends_with('\n') || text.is_empty() {
                true => "",
                false => "\n",
            };
            format!("{text}{separator}\n[sync]\n{line}")
        }
    }
}

fn only_keys(table: &Table, prefix: &str, known: &[&str]) -> Result<(), Problem> {
    match table.keys().find(|key| !known.contains(&key.as_str())) {
        Some(key) => Err(Problem::UnknownKey {
            key: format!("{prefix}{key}"),
        }),
        None => Ok(()),
    }
}

fn subtable<'a>(table: &'a Table, key: &'static str) -> Result<Option<&'a Table>, Problem> {
    match table.get(key) {
        None => Ok(None),
        Some(Value::Table(inner)) => Ok(Some(inner)),
        Some(_) => Err(Problem::NotATable { key }),
    }
}

/// The non-empty string at `key` of `table`, if both are there; `path` names it in an error.
fn string(table: Option<&Table>, key: &str, path: &'static str) -> Result<Option<String>, Problem> {
    match table.and_then(|t| t.get(key)) {
        None => Ok(None),
        Some(Value::String(s)) if s.is_empty() => Err(Problem::Empty { key: path }),
        Some(Value::String(s)) => Ok(Some(s.clone())),
        Some(_) => Err(Problem::NotAString { key: path }),
    }
}

/// Why an existing file is not overwritten: the repository space it names, whatever its format,
/// or only that it exists.
fn existing_problem(file: &Path) -> Problem {
    let named = fs::read_to_string(file)
        .ok()
        .and_then(|text| text.parse::<Table>().ok())
        .and_then(|table| match table.get("space")?.get("repository")? {
            Value::String(s) if !s.is_empty() => Some(s.clone()),
            _ => None,
        });
    match named {
        Some(repository) => Problem::AlreadyNamesSpace { repository },
        None => Problem::AlreadyExists,
    }
}

fn io_problem(e: &io::Error) -> Problem {
    Problem::Io {
        kind: e.kind(),
        message: e.to_string(),
    }
}
