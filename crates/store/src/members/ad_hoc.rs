//! The ad-hoc space of a role session's role (RFC 0001, "Roles in a space", "The role record",
//! "Starting a role session", "Ending a session's member"; RFC 0009, "Members and roles";
//! RFC 0011, "One ad-hoc space per role"; decided by the owner, NXS-339, NXS-342, NXS-442).
//!
//! The member that adds a role session keeps one ad-hoc space per role in its repository, and is
//! its admin: it creates the space (`createAdHoc`, with nothing copied) only for the repository's
//! first session of that role, and adds every later session of the role to the same space, as a
//! reader, writing the session's `spaceMember` record there, keyed by its member id, the same as in
//! the repository space. The device that adds pm does the same for pm's own space. A remove keeps
//! the space it empties, for the next session of that role.
//!
//! `nexus-flow.toml` names no ad-hoc space: a database finds the ad-hoc spaces it holds by their
//! `spaceKind` marker among every space it lists. The space of a role is the first of them, in
//! the order of their ids, that this member administers and that holds a record with that role
//! of a member that also has a record in the repository space, so a device that holds the spaces
//! of several repositories gives each repository its own (decided by coder on NXS-460). A session
//! reads its role only from its record in an ad-hoc space where it is a reader, so neither its
//! own writes nor a space it created itself, where it would be an admin, give it a role.

use std::collections::HashSet;

use nocentraldb::{
    AddMember, ErrorCode, Fingerprint, Invitation, MemberId, Role, Space, SpaceModel,
};

use super::record::{self, Record};
use super::tags::Tag;
use super::{MemberError, TicketRef};
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::space_kind::SpaceKind;
use crate::space_marker::{self, Marked};

/// Adds the member `invitation` names, which was just added as `member`, as a reader of the
/// ad-hoc space of `role`, created first when the repository has none yet, and writes its record
/// with `role`, `ticket` and `tag` there.
pub(super) async fn join(
    opened: &Opened,
    invitation: &Invitation,
    fingerprint: Option<Fingerprint>,
    member: MemberId,
    role: &str,
    ticket: Option<&TicketRef>,
    tag: &Tag,
) -> Result<(), MemberError> {
    let space = match of_role(opened, role).await? {
        Some(space) => space,
        None => space_marker::create_ad_hoc(opened.db()).await?,
    };
    let options = AddMember {
        role: Role::Reader,
        fingerprint,
    };
    match space.members().add(invitation, options).await {
        Err(e) if e.code() != ErrorCode::AlreadyMember => return Err(e.into()),
        _ => {}
    }
    record::write_held(opened, &space, member, role, ticket, Some(tag)).await
}

/// The ad-hoc space of `role` in the repository `opened` holds first: the first held ad-hoc space
/// this member administers that holds a record with `role` of a member with a record in the
/// repository space. `None` when there is none.
async fn of_role(opened: &Opened, role: &str) -> Result<Option<Space>, MemberError> {
    let Some((_, Some(repository))) = opened.spaces().first() else {
        return Ok(None);
    };
    let here: HashSet<String> = record::roles(opened.db(), repository)
        .await?
        .into_iter()
        .map(|(member, _)| member)
        .collect();
    for space in held(opened).await? {
        match super::admin(&space).await {
            Ok(()) => {}
            Err(MemberError::NotAdmin { .. }) => continue,
            Err(e) => return Err(e),
        }
        let records = record::roles(opened.db(), &space).await?;
        if records
            .iter()
            .any(|(member, r)| r.as_deref() == Some(role) && here.contains(member))
        {
            return Ok(Some(space));
        }
    }
    Ok(None)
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

/// The record this database's member has in the first ad-hoc space where it is a reader and has
/// a record; `None` when it has none.
pub(super) async fn own_record(opened: &Opened) -> Result<Option<Record>, MemberError> {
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
            return Ok(Some(record));
        }
    }
    Ok(None)
}

/// Removes `member` from every ad-hoc space the database holds where it is a current member and
/// this database's member is an admin: the spaces this member gave it. A space the remove leaves
/// with no member but this one stays, its marker and records included, for the next session of
/// its role.
pub(super) async fn remove(opened: &Opened, member: MemberId) -> Result<(), MemberError> {
    for space in held(opened).await? {
        let members = space.members().list().await?;
        let admin = members
            .iter()
            .any(|m| m.is_self && m.role == Some(Role::Admin));
        if admin && members.iter().any(|m| m.id == member) {
            space.members().remove(member).await?;
        }
    }
    Ok(())
}
