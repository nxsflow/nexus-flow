//! The records a device writes for itself once it was paired into an account by a device that
//! writes none, such as an app that paired it by scan, or manufakt.io's connect page with
//! `join=nxs` (decided by the owner, NXS-451; RFC 0012, "Leg 2: the pairing"): in each space it
//! was added to that holds no record of it, it writes one with the role another device of the same
//! account holds there, and one tag in every space, as `nxs member add` gives one. Where no device
//! of its account holds a record, it writes none.

use super::tags::Tag;
use super::taken::Taken;
use super::{record, MemberError};
use crate::opened::Opened;

/// Writes the device's own record in each held space that has none of it, and returns how many it
/// wrote.
pub async fn write(opened: &Opened) -> Result<usize, MemberError> {
    let mut given: Option<Tag> = None;
    let mut written = 0;
    for (id, space) in opened.spaces() {
        let Some(space) = space else { continue };
        let members = space.members().list().await?;
        let Some(me) = members.iter().find(|m| m.is_self) else {
            continue;
        };
        if record::read(opened.db(), space, me.id).await?.is_some() {
            continue;
        }
        let mut role = None;
        for other in members
            .iter()
            .filter(|m| !m.is_self && m.account == me.account)
        {
            if let Some(found) = record::read(opened.db(), space, other.id)
                .await?
                .and_then(|r| r.role)
            {
                role = Some(found);
                break;
            }
        }
        let Some(role) = role else { continue };
        let tag = match given {
            Some(tag) => tag,
            None => Taken::read(opened.db(), [space])
                .await?
                .choose(None, None, me.id)?,
        };
        record::write(opened, id, space, me.id, &role, None, Some(&tag)).await?;
        given = Some(tag);
        written += 1;
    }
    Ok(written)
}

/// Writes, in each space the database holds where this device holds a record with a role, open or
/// not, the record of each other device of its account that holds none, with that role and one tag
/// each: the records of the devices NoCentralDB added to a space this device administers (its RFC
/// 0010, "Which spaces a new device joins"; NOC-979), when this device created the space or paired
/// the other device, as a pairing device writes a new device's record (NXS-275, NXS-552; RFC 0012,
/// "When the device already holds an account"). Returns how many it wrote.
pub async fn write_account(opened: &Opened) -> Result<usize, MemberError> {
    let mut written = 0;
    for (id, space) in opened.copies().await? {
        let members = space.members().list().await?;
        let Some(me) = members.iter().find(|m| m.is_self) else {
            continue;
        };
        let Some(role) = record::read(opened.db(), &space, me.id)
            .await?
            .and_then(|r| r.role)
        else {
            continue;
        };
        for other in members
            .iter()
            .filter(|m| !m.is_self && m.account == me.account)
        {
            if record::read(opened.db(), &space, other.id).await?.is_some() {
                continue;
            }
            let tag = Taken::read(opened.db(), [&space])
                .await?
                .choose(None, None, other.id)?;
            if opened.held(&id) == Some(true) {
                record::write(opened, &id, &space, other.id, &role, None, Some(&tag)).await?;
            } else {
                record::write_held(opened, &space, other.id, &role, None, Some(&tag)).await?;
            }
            written += 1;
        }
    }
    Ok(written)
}
