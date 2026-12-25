//! The guards on a factory space's history (RFC 0013, "Changing a rule: proposals, acceptance and
//! history"). A `factoryChange` is write-once, like a decision: the store refuses every write to
//! one after its creation (`crate::write_once`). And a change that writes a text into a factory
//! space, a `factoryText`, a `factoryRole` or GENESIS, must record a `factoryChange` in the same
//! change, or the store refuses the whole of it: the history of a part is then the chain of its
//! changes, and a gap in it shows only an edit by a client that writes outside the store.
//!
//! GENESIS in the repository space, the copy the switch retires, takes no change record.

use std::fmt;

use crate::space_kind::SpaceKind;

/// The collection of the history of a factory space.
pub const CHANGE: &str = "factoryChange";

/// The factory module's write-once collections.
pub const WRITE_ONCE: &[&str] = &[CHANGE];

/// The collection of a factory space's texts, each found by its part.
pub const TEXT: &str = "factoryText";

/// Every part a `factoryText` holds, as the model's choice of `part` names them.
pub const PARTS: &[&str] = &[
    "factory",
    "config",
    "status-note",
    "merge-gate-rules",
    "merge-gate-prompt",
    "merge-gate-schema",
];

/// The collections whose writes into a factory space need a change record: the texts.
pub const TEXTS: &[&str] = &[TEXT, "factoryRole", "genesisText"];

/// What one change has written so far, for the check that a text comes with its change record.
#[derive(Debug, Default)]
pub(crate) struct Written {
    /// The collection of the first text the change wrote, if any.
    text: Option<String>,
    /// Whether the change created a change record.
    change: bool,
}

impl Written {
    /// Notes a write of `collection`.
    pub(crate) fn note(&mut self, collection: &str) {
        if collection == CHANGE {
            self.change = true;
        } else if self.text.is_none() && TEXTS.contains(&collection) {
            self.text = Some(collection.to_owned());
        }
    }

    /// Whether the change may be written into a space of kind `kind`: outside a factory space
    /// always, in one only when it wrote no text or wrote a change record too.
    pub(crate) fn check(&self, kind: Option<SpaceKind>) -> Result<(), ChangeMissing> {
        match &self.text {
            Some(collection) if kind == Some(SpaceKind::Factory) && !self.change => {
                Err(ChangeMissing {
                    collection: collection.clone(),
                })
            }
            _ => Ok(()),
        }
    }
}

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_are_the_models_choice_of_part() {
        let lock: serde_json::Value = serde_json::from_str(crate::model::LOCK).unwrap();
        let options = &lock["collections"][TEXT]["fields"]["part"]["options"];
        assert_eq!(options, &serde_json::json!(PARTS));
    }
}
