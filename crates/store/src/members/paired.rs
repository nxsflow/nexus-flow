//! The record of a device the pairing device's account gained (RFC 0001, "The role record",
//! "Joining a further device"): NoCentralDB adds a newly paired device, as admin, to every space
//! where the pairing device is an admin, and writes no `spaceMember` record. As the member that
//! adds another writes its record in the same step, the pairing device writes one in each such
//! space, with its own role, since the new device is another device of the same person, and one
//! tag in every space, as `nxs member add` gives one (RFC 0002, "Ticket ids"). A pairing device
//! without a record of its own gives the role `owner`, the role of the owner's devices. In the
//! spaces the database holds but the engine has not open, it writes the record where it holds a
//! role itself, with that role (`super::own::write_account_for`; NXS-552).

use nocentraldb::{MemberId, Space};

use super::owner::OWNER;
use super::tags::Tag;
use super::taken::Taken;
use super::{ids, record, MemberError};
use crate::opened::Opened;

/// The current members of each space `opened` holds, before a pairing adds the new device.
pub(crate) async fn before(opened: &Opened) -> Result<Vec<Vec<MemberId>>, MemberError> {
    let mut before = Vec::new();
    for (_, space) in opened.spaces() {
        before.push(match space {
            Some(space) => ids(space).await?,
            None => Vec::new(),
        });
    }
    Ok(before)
}

/// Writes the record of the member each held space gained since `before`, and returns that
/// member, or `None` when no held space gained one. Then writes the record of `paired`, the device
/// just paired, in the spaces the database holds that are not open.
pub(crate) async fn write(
    opened: &Opened,
    before: &[Vec<MemberId>],
    paired: MemberId,
) -> Result<Option<MemberId>, MemberError> {
    let mut given: Option<Tag> = None;
    let mut gained = None;
    for ((id, space), before) in opened.spaces().iter().zip(before) {
        let Some(space) = space else { continue };
        let Some(member) = ids(space).await?.into_iter().find(|m| !before.contains(m)) else {
            continue;
        };
        let tag = match given {
            Some(tag) => tag,
            None => Taken::read(opened.db(), [space])
                .await?
                .choose(None, None, member)?,
        };
        let role = own_role(opened, space).await?;
        record::write(opened, id, space, member, &role, None, Some(&tag)).await?;
        given = Some(tag);
        gained = Some(member);
    }
    // NoCentralDB added the device to every space this device administers, open or not; the
    // spaces this engine does not have open get its record with this device's role there.
    super::own::write_account_for(opened, paired).await?;
    Ok(gained)
}

/// The role this database's member's record gives it in `space`, or `owner` without one.
async fn own_role(opened: &Opened, space: &Space) -> Result<String, MemberError> {
    let me = space
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self);
    let role = match me {
        Some(me) => record::read(opened.db(), space, me.id)
            .await?
            .and_then(|r| r.role),
        None => None,
    };
    Ok(role.unwrap_or_else(|| OWNER.to_owned()))
}
