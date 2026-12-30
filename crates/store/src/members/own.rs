//! The records a device writes for itself once it was paired into an account by a device that
//! writes none, such as an app that paired it by scan, or manufakt.io's connect page with
//! `join=nxs` (decided by the owner, NXS-451; RFC 0012, "Leg 2: the pairing"): in each space it
//! was added to that holds no record of it, it writes one with the role another device of the same
//! account holds there, and one tag in every space, as `nxs member add` gives one; a record that
//! holds only a tag gets the role and keeps its tag. Where no device of its account holds a
//! record, it writes none. Every sync of a device does this again, so a space the setup's step
//! never reached gets the record later (NXS-647).
//!
//! The records a device writes for the account's other devices NoCentralDB added to a space this
//! device administers (its RFC 0010, "Which spaces a new device joins"; NOC-979), with this
//! device's own role there (NXS-275, NXS-552; RFC 0012, "When the device already holds an
//! account"): [`write_account_in`] in a space it just created, [`write_account_for`] for a device
//! it just paired, in every space it holds, and [`write_account`] in its open spaces once the setup
//! synced. Only members of kind device get a record this way: an agent of the account shares its
//! account but is given its role by the member that adds it.

use std::time::Duration;

use nocentraldb::{MemberId, MemberKind, Space};

use super::tags::Tag;
use super::taken::Taken;
use super::{record, MemberError};
use crate::opened::Opened;

/// Writes the device's own record in each held space that has none of it, or one without a role,
/// and returns how many it wrote.
pub async fn write(opened: &Opened) -> Result<usize, MemberError> {
    let mut given: Option<Tag> = None;
    let mut written = 0;
    for (id, space) in opened.spaces() {
        let Some(space) = space else { continue };
        let members = space.members().list().await?;
        let Some(me) = members
            .iter()
            .find(|m| m.is_self && m.kind == MemberKind::Device)
        else {
            continue;
        };
        // A record that holds a role is the device's; one that holds only a tag, such as `nxs
        // member retag` writes for a member nexus-flow did not add, gets its role and keeps its
        // tag (NXS-647).
        let existing = record::read(opened.db(), space, me.id).await?;
        if existing.as_ref().is_some_and(|r| r.role.is_some()) {
            continue;
        }
        let mut role = None;
        for other in members
            .iter()
            .filter(|m| !m.is_self && m.account == me.account && m.kind == MemberKind::Device)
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
        let kept = existing
            .as_ref()
            .and_then(|r| r.tag.as_deref()?.parse::<Tag>().ok());
        let tag = match (kept, given) {
            (Some(tag), _) | (None, Some(tag)) => tag,
            (None, None) => Taken::read(opened.db(), [space])
                .await?
                .choose(None, None, me.id)?,
        };
        let ticket = existing.and_then(|r| r.ticket);
        record::write(opened, id, space, me.id, &role, ticket.as_ref(), Some(&tag)).await?;
        given = given.or(Some(tag));
        written += 1;
    }
    Ok(written)
}

/// Writes, in each open space where this device holds a record with a role, the record of each
/// other device of its account that holds none: the setup's step once the moved space synced.
/// Returns how many it wrote.
pub async fn write_account(opened: &Opened) -> Result<usize, MemberError> {
    let open = opened
        .spaces()
        .iter()
        .filter_map(|(id, space)| space.clone().map(|space| (*id, space)))
        .collect();
    write_records(opened, open, None).await
}

/// Waits, at most `timeout`, until each open space where this device holds a record with a role
/// also holds another device of its account (NXS-672). NoCentralDB adds those devices to a space
/// this device administers only once its database knows them from the account space, and a sync of
/// the open spaces does not wait for the account space: the setup waits here before it writes
/// their records with [`write_account`]. It waits for one other device in each space, not for all
/// of them: a device the account space brings later is added after this returns, and gets its
/// record when it syncs (NXS-647). Gives whether one came in time; a `timeout` of zero looks not
/// at all. It writes nothing.
pub async fn wait_for_account(opened: &Opened, timeout: Duration) -> Result<bool, MemberError> {
    let deadline = crate::clock::Instant::now() + timeout;
    loop {
        if crate::clock::Instant::now() >= deadline {
            return Ok(false);
        }
        if account_in_each(opened).await? {
            return Ok(true);
        }
        crate::clock::sleep(crate::sync::POLL).await;
    }
}

/// Whether each open space where this device holds a record with a role holds another device of
/// its account.
async fn account_in_each(opened: &Opened) -> Result<bool, MemberError> {
    for (_, space) in opened.spaces() {
        let Some(space) = space else {
            continue;
        };
        let members = space.members().list().await?;
        let Some(me) = members.iter().find(|m| m.is_self) else {
            continue;
        };
        let role = record::read(opened.db(), space, me.id)
            .await?
            .and_then(|r| r.role);
        if role.is_none() {
            continue;
        }
        let other = members
            .iter()
            .any(|m| !m.is_self && m.account == me.account && m.kind == MemberKind::Device);
        if !other {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Writes, in the open space `id` this device just created, the record of each other device of its
/// account that NoCentralDB added there. Returns how many it wrote.
pub async fn write_account_in(
    opened: &Opened,
    id: &crate::id::SpaceId,
) -> Result<usize, MemberError> {
    let open = opened
        .spaces()
        .iter()
        .filter(|(open, _)| open == id)
        .filter_map(|(id, space)| space.clone().map(|space| (*id, space)))
        .collect();
    write_records(opened, open, None).await
}

/// Writes the record of the device `member` this device just paired, in each space the database
/// holds, open or not, where it holds none and this device holds a role. Returns how many it
/// wrote.
pub async fn write_account_for(opened: &Opened, member: MemberId) -> Result<usize, MemberError> {
    let held = opened.copies().await?;
    write_records(opened, held, Some(member)).await
}

/// Writes, in each of `spaces` where this device holds a record with a role, the record of each
/// other device of its account that holds none, or only of `only`, with that role and one tag
/// each.
async fn write_records(
    opened: &Opened,
    spaces: Vec<(crate::id::SpaceId, Space)>,
    only: Option<MemberId>,
) -> Result<usize, MemberError> {
    let mut written = 0;
    for (id, space) in spaces {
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
        for other in members.iter().filter(|m| {
            !m.is_self
                && m.account == me.account
                && m.kind == MemberKind::Device
                && only.is_none_or(|only| m.id == only)
        }) {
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
