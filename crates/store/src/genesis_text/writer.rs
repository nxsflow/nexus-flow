//! Who writes changes from git into the space (RFC 0004, "One writer from git"; decided by the
//! owner, NXS-426): the repository's pm, the member whose role record in the repository space
//! reads `pm`; in a repository space with no current pm member, the owner's devices. Two writers
//! could insert the same change twice, which the rich text would keep.

use nocentraldb::Space;

use super::GenesisTextError;
use crate::members::{list_in, MemberError};
use crate::opened::Opened;

const PM: &str = "pm";
const OWNER: &str = "owner";

/// Whether this database's member writes changes from git into `space`.
pub(super) async fn is_writer(opened: &Opened, space: &Space) -> Result<bool, GenesisTextError> {
    let members = list_in(opened.db(), space).await.map_err(member)?;
    let me = space
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self)
        .map(|m| m.id.to_string());
    let Some(me) = me else {
        return Ok(false);
    };
    let role = members
        .iter()
        .find(|m| m.member == me)
        .and_then(|m| m.role.as_deref());
    let has_pm = members.iter().any(|m| m.role.as_deref() == Some(PM));
    Ok(match role {
        Some(PM) => true,
        Some(OWNER) => !has_pm,
        _ => false,
    })
}

fn member(e: MemberError) -> GenesisTextError {
    GenesisTextError::Database {
        message: e.to_string(),
    }
}
