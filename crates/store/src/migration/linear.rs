//! The import of a Linear team's tickets (NXS-427): what the repository space holds of an earlier
//! import ([`Held`]), and the changes an import writes ([`NewTicket`], [`LinkChange`],
//! [`NewWork`], [`NewNote`]). Which ticket gets which change is the migrate crate's mapping; this
//! module only reads and writes.
//!
//! An imported ticket keeps its Linear identifier, such as `NXS-427`, in `v1Id`, the id the
//! ticket had before v2 (decided by pm, NXS-427), so `byV1Id` finds it and the on-main rule reads
//! commit titles that name it. Every write is one change, and a change names tickets by their
//! identifier.

use std::collections::{BTreeMap, BTreeSet};

use super::replay::{Field, ReplayError};
use crate::opened::Opened;

/// What the repository space holds of the tickets an import names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Held {
    /// The tickets that hold a Linear identifier in `v1Id`, by identifier.
    pub tickets: BTreeMap<String, HeldTicket>,
    /// Each key the import would mint that a ticket already holds, with that ticket's `v1Id`.
    pub keys: BTreeMap<String, Option<String>>,
    /// Whether a current member of the space holds the import's tag.
    pub tag_held: bool,
}

/// An imported ticket as the space holds it, its edges named by the identifiers of the imported
/// tickets they point to; an edge to a ticket without a `v1Id` is left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldTicket {
    pub key: String,
    /// The scalar fields an import compares with Linear: `type`, `title`, `status`,
    /// `resolution` and `priority`, those that are set, as text.
    pub fields: BTreeMap<String, String>,
    pub parent: Option<String>,
    pub depends_on: BTreeSet<String>,
    pub mentions: BTreeSet<String>,
    pub replaced_by: Option<String>,
    /// Its notes, each as its `createdAt` and its body.
    pub notes: BTreeSet<(String, String)>,
    /// Its work links, each as its URL, or for a link without one its branch and commit.
    pub work: BTreeSet<String>,
}

/// A ticket an import creates, with its first note.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTicket {
    /// The Linear identifier, written into `v1Id`.
    pub identifier: String,
    /// Its key, `<tag>.<Linear number>`.
    pub key: String,
    /// The scalar fields it is created with, by their stored name.
    pub fields: Vec<(&'static str, Field)>,
    pub labels: Vec<String>,
    /// `createdAt`, RFC 3339.
    pub created_at: String,
    /// `updatedAt`, RFC 3339.
    pub updated_at: String,
    /// `createdBy` and `updatedBy`: `linear:` and the creator's name.
    pub by: String,
    /// The body of its first note, which names the Linear identifier and URL.
    pub first_note: String,
}

/// The edges an import adds to one ticket, by identifier. Edges are only ever added.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LinkChange {
    pub identifier: String,
    pub parent: Option<String>,
    pub depends_on: Vec<String>,
    pub mentions: Vec<String>,
    pub replaced_by: Option<String>,
}

/// What a work link an import adds links.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WorkKind {
    /// A merged pull request.
    Pr,
    /// A branch that holds the commit.
    Branch,
    /// The Linear issue, for a ticket done in Linear that no commit names.
    Artifact,
}

/// A work link an import adds to a ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewWork {
    pub identifier: String,
    pub kind: WorkKind,
    pub url: Option<String>,
    pub branch: Option<String>,
    pub commit: Option<String>,
    /// `createdAt`, RFC 3339.
    pub at: String,
}

impl NewWork {
    /// How [`HeldTicket::work`] names this link.
    pub fn held_as(&self) -> String {
        match &self.url {
            Some(url) => url.clone(),
            None => format!(
                "{}@{}",
                self.branch.as_deref().unwrap_or_default(),
                self.commit.as_deref().unwrap_or_default()
            ),
        }
    }
}

/// A note an import adds to a ticket: a Linear comment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewNote {
    pub identifier: String,
    pub body: String,
    /// `createdAt`, RFC 3339.
    pub created_at: String,
    /// `createdBy`: `linear:` and the author's name.
    pub by: String,
    /// The note it answers, as its `createdAt` and body.
    pub reply_to: Option<(String, String)>,
}

/// Reads what the repository space holds of the import of `identifiers`: their tickets, which of
/// the keys `keys` a ticket holds, and whether a current member holds `tag`.
pub async fn held(
    _opened: &Opened,
    _identifiers: &[String],
    _keys: &[String],
    _tag: &str,
) -> Result<Held, ReplayError> {
    todo!()
}

/// Creates the ticket `ticket` with its first note, as one change.
pub async fn create(_opened: &Opened, _ticket: &NewTicket) -> Result<(), ReplayError> {
    todo!()
}

/// Adds the edges of `link` to its ticket, as one change.
pub async fn link(_opened: &Opened, _link: &LinkChange) -> Result<(), ReplayError> {
    todo!()
}

/// Adds the work link `work` to its ticket, as one change.
pub async fn work(_opened: &Opened, _work: &NewWork) -> Result<(), ReplayError> {
    todo!()
}

/// Adds the note `note` to its ticket, as one change.
pub async fn note(_opened: &Opened, _note: &NewNote) -> Result<(), ReplayError> {
    todo!()
}

#[cfg(test)]
mod tests;
