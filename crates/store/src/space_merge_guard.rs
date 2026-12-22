//! The merge of a second copy of the project into the account's space (RFC 0012, "When a second
//! copy of the project merges"; NXS-554): a merge is one `spaceMerge` object in the space merged
//! into, and each object it copied has one `spaceMergeRecord`. Only the merge writes either
//! collection, through its own write path,
//! [`Opened::write_as_merge`](crate::opened::Opened::write_as_merge); every other write that names
//! one is refused ([`MERGE_ONLY`]). A record is the record of what was copied, so the store's
//! write-once guard (`crate::write_once`) refuses every change to an existing one ([`WRITE_ONCE`]).
//! A merge is not write-once: its `state` and `endedAt` change as it goes on.

use std::fmt;

/// The collection of a merge.
pub const MERGE: &str = "spaceMerge";

/// The collection of the records.
pub const RECORDS: &str = "spaceMergeRecord";

/// The collections only the merge writes.
pub const MERGE_ONLY: &[&str] = &[MERGE, RECORDS];

/// The merge's write-once collections: its records.
pub const WRITE_ONCE: &[&str] = &[RECORDS];

/// Why a write was refused: its collection is written only by the merge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeOnly {
    /// The collection the write was for.
    pub collection: String,
}

impl fmt::Display for MergeOnly {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} is written only by the merge of a second copy of the project, so this write is refused",
            self.collection
        )
    }
}

impl std::error::Error for MergeOnly {}

/// Whether a write of `collection` may be made, by the merge when `by_merge`.
pub fn check(collection: &str, by_merge: bool) -> Result<(), MergeOnly> {
    if by_merge || !MERGE_ONLY.contains(&collection) {
        Ok(())
    } else {
        Err(MergeOnly {
            collection: collection.to_owned(),
        })
    }
}
