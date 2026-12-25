//! The guards on a factory space's history (RFC 0013, "Changing a rule: proposals, acceptance and
//! history").

use std::fmt;

/// Why a write was refused: it writes a text into a factory space without the `factoryChange`
/// record that names it, in the same change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangeMissing {
    /// The collection of the text the write was for.
    pub collection: String,
}

impl fmt::Display for ChangeMissing {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a write of {} into a factory space records its factoryChange in the same change, so this write is refused",
            self.collection
        )
    }
}

impl std::error::Error for ChangeMissing {}
