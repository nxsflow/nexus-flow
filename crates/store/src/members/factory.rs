//! The records of the members a factory space starts with (RFC 0013, "Members and roles in the
//! factory space"): the device that creates it, and the account's other devices NoCentralDB adds
//! to every space a device of the account administers (its RFC 0010, "Which spaces a new device
//! joins"; NXS-552). Each gets the role the creating device holds in the space the factory space
//! belongs to, and no tag: nobody mints a key in a factory space.

use nocentraldb::{MemberKind, Space};

use super::{record, MemberError};
use crate::opened::Opened;

/// Writes, in the factory space `space` this device just created, its own record and the record
/// of each other device of its account with `role`, without a tag.
pub(crate) async fn write_created(
    opened: &Opened,
    space: &Space,
    role: &str,
) -> Result<(), MemberError> {
    let members = space.members().list().await?;
    let Some(me) = members.iter().find(|m| m.is_self) else {
        return Err(MemberError::Database {
            message: "the device is not a member of the factory space it created".to_owned(),
        });
    };
    for member in members
        .iter()
        .filter(|m| m.is_self || (m.account == me.account && m.kind == MemberKind::Device))
    {
        record::write_held(opened, space, member.id, role, None, None).await?;
    }
    Ok(())
}
