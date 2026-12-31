//! There is no move back (RFC 0013, "Moving a goal to the coordination"): a goal moves from a
//! repository space to the coordination space and never the other way. The store's one write path
//! refuses, with `goal_move_is_one_way`, every write that sets `movedTo` on a goal of a
//! coordination space, the field that would send it to a repository, or `movedFrom` on a goal of a
//! repository space, the field that would say it came from the coordination. Only `nxs goal
//! move` writes either field, and it writes them the one way.

use std::fmt;

use crate::coordination_keys::GOALS;
use crate::space_kind::SpaceKind;

/// A write that would move a goal the other way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OneWay {
    /// The field the write set: `movedTo` or `movedFrom`.
    pub field: &'static str,
    /// The kind of space the goal is in.
    pub space: SpaceKind,
}

impl OneWay {
    /// The refusal's code.
    pub fn code(&self) -> &'static str {
        "goal_move_is_one_way"
    }
}

impl fmt::Display for OneWay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "a goal moves from a repository to the coordination only, never back: {} is not written on a goal of a {} space",
            self.field,
            self.space.name()
        )
    }
}

/// Refuses a write of `fields` to `collection` in a space of `kind` that moves a goal the other
/// way.
pub(crate) fn check<'a>(
    collection: &str,
    kind: Option<SpaceKind>,
    mut fields: impl Iterator<Item = &'a str>,
) -> Result<(), OneWay> {
    if collection != GOALS {
        return Ok(());
    }
    let refused = match kind {
        Some(SpaceKind::Coordination) => "movedTo",
        Some(SpaceKind::Repository) => "movedFrom",
        _ => return Ok(()),
    };
    match fields.any(|field| field == refused) {
        true => Err(OneWay {
            field: refused,
            space: kind.expect("a kind refuses a field"),
        }),
        false => Ok(()),
    }
}
