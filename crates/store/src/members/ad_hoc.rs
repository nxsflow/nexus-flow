//! A role session's ad-hoc space (RFC 0001, "Roles in a space", "The role record", "Starting a
//! role session", "Ending a session's member"; RFC 0009, "Members and roles"; decided by the
//! owner, NXS-339, NXS-342).
//!
//! The member that adds a role session creates the space (`createAdHoc`, with nothing copied),
//! is its admin, adds the session there as a reader and writes the session's `spaceMember` record
//! there, the same as in the repository space. `nexus-flow.toml` names no ad-hoc space: a
//! database finds the ad-hoc spaces it holds by their `spaceKind` marker among every space it
//! lists. A session reads its role only from the record in an ad-hoc space where it is a reader,
//! so neither its own writes nor a space it created itself, where it would be an admin, give it a
//! role.

use nocentraldb::{AddMember, Fingerprint, Invitation, MemberId, Role, Space, SpaceModel};

use super::record::{self, Record};
use super::tags::Tag;
use super::{MemberError, TicketRef};
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::space_kind::SpaceKind;
use crate::space_marker::{self, Marked};

/// Creates the ad-hoc space of the member `invitation` names, which was just added as `member`,
/// adds it there as a reader, and writes its record with `role`, `ticket` and `tag` there.
pub(super) async fn create(
    opened: &Opened,
    invitation: &Invitation,
    fingerprint: Option<Fingerprint>,
    member: MemberId,
    role: &str,
    ticket: Option<&TicketRef>,
    tag: &Tag,
) -> Result<(), MemberError> {
    opened.writable()?;
    let space = space_marker::create_ad_hoc(opened.db()).await?;
    let options = AddMember {
        role: Role::Reader,
        fingerprint,
    };
    space.members().add(invitation, options).await?;
    record::write_held(opened, &space, member, role, ticket, Some(tag)).await
}

/// The ad-hoc spaces the database holds that are not open, in the order of their ids: every
/// space it lists, of nexus-flow's model and held, whose marker names an ad-hoc space.
pub(crate) async fn held(opened: &Opened) -> Result<Vec<Space>, MemberError> {
    let mut found = Vec::new();
    for info in opened.db().spaces().list().await? {
        let id = SpaceId(info.id);
        if info.joining || info.model != Some(SpaceModel::Ours) || opened.held(&id).is_some() {
            continue;
        }
        let Some(space) = opened.copy(&id).await? else {
            continue;
        };
        if space_marker::read_held(opened, &space).await? == Marked::Kind(SpaceKind::AdHoc) {
            found.push(space);
        }
    }
    Ok(found)
}

/// An ad-hoc space this device created for a session's pairing and left empty, for the next
/// session's accept to take instead of creating another (`super::session`): the first held ad-hoc
/// space whose only member is this one, as its admin, and that holds no `spaceMember` record.
/// NoCentralDB 0.7.0-alpha.16 cannot delete a space, and its last admin cannot leave it. A space
/// a session was removed from keeps that session's record, so it is never taken: a new session
/// never reads what an earlier one left there.
pub(super) async fn unused(opened: &Opened) -> Result<Option<Space>, MemberError> {
    for space in held(opened).await? {
        let members = space.members().list().await?;
        let alone = match members.as_slice() {
            [me] => me.is_self && me.role == Some(Role::Admin),
            _ => false,
        };
        if alone && record::tags(opened.db(), &space).await?.is_empty() {
            return Ok(Some(space));
        }
    }
    Ok(None)
}

/// The ad-hoc spaces where this database's member is an admin and a current member, a reader
/// other than itself, has a record with a role, each with that role, in the order of their ids:
/// the spaces of the sessions this member added, where pm writes their copies of the rules (RFC
/// 0013, "How a role session reads its rules"). A space whose session was removed is not among
/// them.
pub(crate) async fn sessions(opened: &Opened) -> Result<Vec<(Space, String)>, MemberError> {
    Ok(sessions_with_readers(opened)
        .await?
        .into_iter()
        .map(|(space, role, _)| (space, role))
        .collect())
}

/// The space and role of the session `member` among [`sessions`]; `None` when this member added
/// no session `member` an ad-hoc space.
pub(crate) async fn session_of(
    opened: &Opened,
    member: MemberId,
) -> Result<Option<(Space, String)>, MemberError> {
    Ok(sessions_with_readers(opened)
        .await?
        .into_iter()
        .find(|(_, _, reader)| *reader == member)
        .map(|(space, role, _)| (space, role)))
}

/// [`sessions`], each with its session's member id.
async fn sessions_with_readers(
    opened: &Opened,
) -> Result<Vec<(Space, String, MemberId)>, MemberError> {
    let mut found = Vec::new();
    for space in held(opened).await? {
        let members = space.members().list().await?;
        let admin = members
            .iter()
            .any(|m| m.is_self && m.role == Some(Role::Admin));
        if !admin {
            continue;
        }
        let reader = members
            .iter()
            .find(|m| !m.is_self && m.role == Some(Role::Reader));
        let Some(reader) = reader else {
            continue;
        };
        let role = record::read(opened.db(), &space, reader.id)
            .await?
            .and_then(|r| r.role);
        if let Some(role) = role {
            let reader = reader.id;
            found.push((space, role, reader));
        }
    }
    Ok(found)
}

/// The record this database's member has in the first ad-hoc space where it is a reader and has
/// a record; `None` when it has none.
pub(super) async fn own_record(opened: &Opened) -> Result<Option<Record>, MemberError> {
    Ok(own(opened).await?.map(|(_, record)| record))
}

/// The first ad-hoc space where this database's member is a reader and has a record: the space of
/// its role, where pm writes its copies of the rules (RFC 0013, "How a role session reads its
/// rules"); `None` when it has none.
pub(crate) async fn own_space(opened: &Opened) -> Result<Option<Space>, MemberError> {
    Ok(own(opened).await?.map(|(space, _)| space))
}

/// The first ad-hoc space where this database's member is a reader and has a record, with the
/// record.
async fn own(opened: &Opened) -> Result<Option<(Space, Record)>, MemberError> {
    for space in held(opened).await? {
        let me = space
            .members()
            .list()
            .await?
            .into_iter()
            .find(|m| m.is_self);
        let Some(me) = me.filter(|m| m.role == Some(Role::Reader)) else {
            continue;
        };
        if let Some(record) = record::read(opened.db(), &space, me.id).await? {
            return Ok(Some((space, record)));
        }
    }
    Ok(None)
}

/// Removes `member` from every ad-hoc space the database holds where it is a current member and
/// this database's member is an admin: the spaces this member gave it. A space the remove leaves
/// with no member but this one is deleted ([`delete`]).
pub(super) async fn remove(opened: &Opened, member: MemberId) -> Result<(), MemberError> {
    opened.writable()?;
    for space in held(opened).await? {
        let members = space.members().list().await?;
        let admin = members
            .iter()
            .any(|m| m.is_self && m.role == Some(Role::Admin));
        if admin && members.iter().any(|m| m.id == member) {
            space.members().remove(member).await?;
            if space.members().list().await?.iter().all(|m| m.is_self) {
                delete(opened, &space).await?;
            }
        }
    }
    Ok(())
}

/// Deletes the ad-hoc space `space` as far as NoCentralDB lets an app (decided by pm, NXS-374):
/// every `spaceMember` record and the `spaceKind` marker, in one change. NoCentralDB cannot
/// delete a space, nor let its last admin leave, so the space itself stays at the relay with
/// nothing but deleted objects; without its marker it is no ad-hoc space to any reader, and
/// `nxs session end` leaves it behind.
async fn delete(opened: &Opened, space: &Space) -> Result<(), MemberError> {
    let mut objects = Vec::new();
    for (collection, index) in [
        (space_marker::COLLECTION, "byKind"),
        (record::COLLECTION, "byTag"),
    ] {
        for object in opened.find_in(space, collection, index, Vec::new()).await? {
            objects.push((collection, object.id()));
        }
    }
    space
        .write(|tx| {
            objects
                .iter()
                .try_for_each(|(collection, id)| tx.delete(collection, *id))
        })
        .await?;
    Ok(())
}
