//! An import's own member (NXS-427), as the move's migration member (RFC 0008, "The migration
//! member", "The run's own relay"): the import writes as a member of its own, with role
//! `migration` and the tag the owner chose, which syncs with the device through a relay on
//! loopback in this process. [`begin`] adds it; [`ImportRun::end`] waits until the device holds
//! every imported ticket as the member wrote it, then removes the member, so its tag is free and
//! the next holder continues its numbering.

use std::fmt;

use nocentraldb::ObjectId;

use crate::data_dir::DataDir;
use crate::migration::linear::LinearError;
use crate::migration::member::MigrationMember;
use crate::migration::run::RunError;
use crate::open::DeviceKeys;
use crate::opened::Opened;

/// Why an import's member could not be added, could not write, or could not be removed.
#[derive(Debug)]
pub enum ImportRunError {
    Run(RunError),
    Linear(LinearError),
}

impl fmt::Display for ImportRunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImportRunError::Run(e) => e.fmt(f),
            ImportRunError::Linear(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ImportRunError {}

/// An import under way.
pub struct ImportRun {
    member: MigrationMember,
}

impl ImportRun {
    /// The import member's database, open on the repository space.
    pub fn writer(&self) -> &Opened {
        todo!()
    }

    /// The import member.
    pub fn member(&self) -> &MigrationMember {
        &self.member
    }

    /// Ends the import: waits until the device holds the tickets of `identifiers` as the member
    /// wrote them, removes the member and stops the relay.
    pub async fn end(self, _identifiers: &[String]) -> Result<(), ImportRunError> {
        todo!()
    }
}

/// Begins an import named `name` for the repository at or above `dir`, as the device whose
/// database is in `data`, through a member with the tag `tag`. `source` names what is imported,
/// such as `linear:NXS`: a member an earlier import of it left behind, killed before it ended, is
/// discarded first.
pub async fn begin(
    _dir: &std::path::Path,
    _data: &DataDir,
    _keys: DeviceKeys,
    _name: &str,
    _source: &str,
    _tag: &str,
) -> Result<ImportRun, ImportRunError> {
    let _: Option<ObjectId> = None;
    todo!()
}

#[cfg(test)]
mod tests;
