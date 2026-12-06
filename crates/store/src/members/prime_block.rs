//! The role file's `prime` block (RFC 0003, "`nxs prime`"): the front matter of
//! `factory/roles/<role>.md` in the working tree, read only at its key `prime`, which chooses the
//! tickets part and the topics of the decisions part of `nxs prime`. It is the one place
//! nexus-flow reads inside the factory's files (RFC 0006, "The factory's files").
//!
//! **Where the block is.** The file's first line is exactly `---`, and the block ends at the next
//! line that is exactly `---`. A file whose first line is anything else has no block.
//!
//! **What it holds.** A YAML mapping; only its key `prime` is read, and a block without `prime`
//! counts as no block. `prime` is a mapping with the optional keys `tickets` (`next` or `own`),
//! `limit` (1 to 100, only with `tickets: next`, 7 when absent) and `topics` (one or more
//! lowercase tags), and no others.
//!
//! **An invalid block.** Anything else, and a role file missing from the working tree, is a
//! [`RoleFileError`]: `nxs prime` then prints as with no block and reports the error.

use std::fmt;
use std::path::Path;

/// The `limit` of `tickets: next` when the block names none, as `nxs ticket next` has.
pub const DEFAULT_LIMIT: u8 = 7;

/// A valid `prime` block.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct PrimeBlock {
    /// The tickets part the block chooses; `None` without `tickets`.
    pub tickets: Option<PrimeTickets>,
    /// The block's `topics`, as written; empty without `topics`.
    pub topics: Vec<String>,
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
    let _ = (root, role_file);
    Ok(None)
}

/// The `prime` block of a role file's text; `file` names the file in the messages.
pub fn parse(file: &str, text: &str) -> Result<Option<PrimeBlock>, RoleFileError> {
    let _ = (file, text);
    Ok(None)
}
