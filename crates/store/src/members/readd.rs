//! Adding a member that is already in the repository space with the same role again (NXS-652):
//! it is added to each space it belongs in and is missing from, such as a coordination space the
//! repository joined after pm was added, and that space's factory space, with the tag its record
//! in the repository space carries and the ticket it names. A space it is already in gets its
//! record only when it holds none, so no space holds two records of it. NoCentralDB adds a member
//! only from its invitation (`Members::add`), so this takes the invitation again, as RFC 0009's
//! "Joining" has an admin add the repository's pm after a join.
//!
//! The checks come first, as for a new member: the tag must be free in every space the member is
//! added to, and a `--tag` other than the one it holds is refused, since that is a retag.

use nocentraldb::{AddMember, Fingerprint, Invitation, MemberId};

use super::tags::Tag;
use super::taken::Taken;
use super::{ids, listed, record, Member, MemberError, Target};
use crate::opened::Opened;

/// The record of `member` in the repository space, when it is a current member there with
/// `role`; `Ok(None)` when it is no member there; [`MemberError::AlreadyMember`] when it is one
/// with another role, or without a record.
pub(super) async fn same_role(
    opened: &Opened,
    targets: &[Target],
    member: MemberId,
    role: &str,
) -> Result<Option<record::Record>, MemberError> {
    let repository = &targets[0];
    if !ids(&repository.space).await?.contains(&member) {
        return Ok(None);
    }
    match record::read(opened.db(), &repository.space, member).await? {
        Some(record) if record.role.as_deref() == Some(role) => Ok(Some(record)),
        _ => Err(MemberError::AlreadyMember {
            space: repository.id,
        }),
    }
}

/// Adds `member`, of `invitation`, whose record in the repository space is `existing`, to each of
/// `targets` it is missing from, and writes each record it lacks.
#[allow(clippy::too_many_arguments)]
pub(super) async fn add(
    opened: &Opened,
    targets: &[Target],
    invitation: &Invitation,
    confirmed: Option<Fingerprint>,
    member: MemberId,
    role: &str,
    named: Option<Tag>,
    existing: record::Record,
) -> Result<Member, MemberError> {
    let mut missing = Vec::new();
    for target in targets {
        missing.push(!ids(&target.space).await?.contains(&member));
    }
    let open_missing = targets
        .iter()
        .zip(&missing)
        .filter(|(t, m)| t.open && **m)
        .map(|(t, _)| &t.space);
    let taken = Taken::read(opened.db(), open_missing).await?;
    let held = existing.tag.as_deref().and_then(|t| t.parse::<Tag>().ok());
    let tag = match (named, held) {
        (Some(named), Some(held)) if named != held => {
            return Err(MemberError::AlreadyMember {
                space: targets[0].id,
            })
        }
        (_, Some(held)) => held,
        (named, None) => taken.choose(named, None, member)?,
    };
    taken.check(tag)?;
    for (target, missing) in targets.iter().zip(missing) {
        if missing {
            let options = AddMember {
                role: target.role.sdk(),
                fingerprint: confirmed,
            };
            opened.writable()?;
            target.space.members().add(invitation, options).await?;
        } else if record::read(opened.db(), &target.space, member)
            .await?
            .is_some()
        {
            continue;
        }
        let ticket = existing.ticket.as_ref();
        if target.open {
            record::write(
                opened,
                &target.id,
                &target.space,
                member,
                role,
                ticket,
                Some(&tag),
            )
            .await?;
        } else {
            record::write_held(opened, &target.space, member, role, ticket, None).await?;
        }
    }
    listed(opened.db(), &targets[0].space, member).await
}
