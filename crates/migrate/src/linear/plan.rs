//! The mapping of a Linear snapshot onto RFC 0002's ticket model (NXS-427; decided by pm). It is
//! pure: from the snapshot, the import's tag, the base branch's commits and what the space holds
//! of an earlier import, it computes every change the import writes and the report.

use std::fmt;

use nexus_flow_store::migration::closed::Base;
use nexus_flow_store::migration::linear::{Held, LinkChange, NewNote, NewTicket, NewWork};

use super::report::ImportReport;
use super::snapshot::Snapshot;

/// Every change an import writes, in the order it writes them: the tickets, then the edges and
/// work links of each ticket, then the notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub tickets: Vec<NewTicket>,
    pub links: Vec<LinkChange>,
    pub works: Vec<NewWork>,
    pub notes: Vec<NewNote>,
    /// The report, with `state` `checked`.
    pub report: ImportReport,
}

/// Why the import refuses. A refusal writes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    /// `--tag` is no tag: two characters, a lower-case letter and then a letter or a digit
    /// (`not_a_tag`).
    NotATag { tag: String },
    /// A current member of the space holds the tag (`tag_held`).
    TagHeld { tag: String },
    /// A ticket that is not the import of this Linear issue holds the key (`key_taken`).
    KeyTaken { key: String, holder: Option<String> },
    /// An earlier import gave the issue a key with another tag (`tag_differs`).
    TagDiffers { identifier: String, key: String },
}

impl PlanError {
    /// The refusal's code.
    pub fn code(&self) -> &'static str {
        match self {
            PlanError::NotATag { .. } => "not_a_tag",
            PlanError::TagHeld { .. } => "tag_held",
            PlanError::KeyTaken { .. } => "key_taken",
            PlanError::TagDiffers { .. } => "tag_differs",
        }
    }
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlanError::NotATag { tag } => write!(
                f,
                "{tag} is no tag: a tag is a lower-case letter and then a letter or a digit"
            ),
            PlanError::TagHeld { tag } => write!(
                f,
                "a member of the repository space holds the tag {tag}; choose a tag nobody holds"
            ),
            PlanError::KeyTaken { key, holder } => match holder {
                Some(holder) => write!(f, "the key {key} is held by the ticket of {holder}"),
                None => write!(f, "the key {key} is held by a ticket created in nexus-flow"),
            },
            PlanError::TagDiffers { identifier, key } => write!(
                f,
                "{identifier} was imported as {key}; run the import again with that key's tag"
            ),
        }
    }
}

impl std::error::Error for PlanError {}

/// The import of `snapshot` with keys of the tag `tag`, into a space that holds `held`, with the
/// commits of `base`.
pub fn plan(
    _snapshot: &Snapshot,
    _tag: &str,
    _base: &Base,
    _held: &Held,
) -> Result<Plan, PlanError> {
    todo!()
}
