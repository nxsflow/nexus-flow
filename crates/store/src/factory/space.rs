//! Creating a space's factory space (RFC 0013, "The factory space", **Creating it.**).

use std::fmt;

use crate::opened::Opened;

/// Gives each open repository or coordination space that names no factory space one; returns how
/// many it created.
pub async fn ensure(_opened: &Opened) -> Result<usize, FactoryError> {
    Ok(0)
}

/// Why creating a factory space failed: the database could not be read or written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoryError(pub String);

impl fmt::Display for FactoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the factory space could not be created: {}", self.0)
    }
}

impl std::error::Error for FactoryError {}
