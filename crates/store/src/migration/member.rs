//! The migration member of a run (RFC 0008, "The migration member").

use std::fmt;

use crate::members::MemberError;
use crate::opened::Opened;

/// The migration member of one run, as the device created and added it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationMember {
    /// The run, the name of the member's folder under `<data dir>/migration/`.
    pub run: String,
    /// The member's id, as 64 lowercase hex digits.
    pub member: String,
    /// Its ticket tag in the repository space.
    pub tag: String,
}

/// Why the migration member could not be created or removed.
#[derive(Debug)]
pub enum MigrationMemberError {
    /// Adding or removing it failed, such as on a device that is not an admin of the repository
    /// space.
    Member(MemberError),
}

impl fmt::Display for MigrationMemberError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MigrationMemberError::Member(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for MigrationMemberError {}

/// Creates the migration member of `run` on the device `device` runs as.
pub async fn create(device: &Opened, run: &str) -> Result<MigrationMember, MigrationMemberError> {
    let _ = (device, run);
    todo!("NXS-179")
}

/// Removes the migration member `member` from the repository space and deletes its folder.
pub async fn remove(device: &Opened, member: &MigrationMember) -> Result<(), MigrationMemberError> {
    let _ = (device, member);
    todo!("NXS-179")
}

#[cfg(test)]
mod tests;
