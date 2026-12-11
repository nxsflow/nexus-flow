//! Why GENESIS could not be read from the space or written into it.

use std::fmt;

use crate::id::SpaceId;
use crate::space_kind::WrongSpace;
use crate::write::WriteError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenesisTextError {
    /// The engine was opened without a checkout, so there is no base branch to copy from.
    NoCheckout,
    /// Git could not be run in the checkout.
    Git,
    /// `factory/GENESIS.md` on the base branch is not UTF-8 text.
    NotUtf8 { commit: String },
    /// The repository space is open, but the database holds none of it yet.
    NotHeld { space: SpaceId },
    /// The collection does not belong in the space written into.
    WrongSpace(WrongSpace),
    /// NoCentralDB refused or failed the read or the write.
    Database { message: String },
}

impl fmt::Display for GenesisTextError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GenesisTextError::NoCheckout => f.write_str(
                "this engine has no checkout: GENESIS is copied from a repository's base branch",
            ),
            GenesisTextError::Git => f.write_str("git could not be run in the checkout"),
            GenesisTextError::NotUtf8 { commit } => write!(
                f,
                "factory/GENESIS.md at {commit} is not UTF-8 text, so it is not copied"
            ),
            GenesisTextError::NotHeld { space } => write!(
                f,
                "this device does not hold the space {space} yet; sync it with nxs sync first"
            ),
            GenesisTextError::WrongSpace(e) => e.fmt(f),
            GenesisTextError::Database { message } => f.write_str(message),
        }
    }
}

impl std::error::Error for GenesisTextError {}

impl From<WriteError> for GenesisTextError {
    fn from(e: WriteError) -> Self {
        match e {
            WriteError::WrongSpace(e) => GenesisTextError::WrongSpace(e),
            WriteError::NotOpen(space) | WriteError::NotHeld(space) => {
                GenesisTextError::NotHeld { space }
            }
            e => GenesisTextError::Database {
                message: e.to_string(),
            },
        }
    }
}

impl From<nocentraldb::Error> for GenesisTextError {
    fn from(e: nocentraldb::Error) -> Self {
        GenesisTextError::Database {
            message: e.to_string(),
        }
    }
}
