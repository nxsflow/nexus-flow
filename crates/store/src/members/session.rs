//! A role session added to its spaces as its pairing is accepted (RFC 0011, "pm joins its
//! spaces"; RFC 0012, "What becomes of `nxs init`, `nxs sign-in` and `nxs member add`";
//! NoCentralDB NOC-1004): the spaces `add` gives a session from its invitation, given instead by
//! the device that accepts its pairing request, which names them in the accept
//! (`IncomingPairing::accept_agent`).
//!
//! [`prepare`] makes the same checks as `add` before any word is typed: the role names its file in
//! `factory/roles/`, this member is an admin of each open space the role belongs in, each is held,
//! and a tag is free. It creates the session's ad-hoc space, since the accept names it and an
//! accepted agent can be added to no further space without its invitation. NoCentralDB 0.7.0-alpha.16
//! cannot delete a space, so one a request left empty, because it lapsed, was declined or withdrawn,
//! or its challenge failed, is taken by the next session's accept instead of creating another
//! ([`super::ad_hoc::unused`]). [`Prepared::spaces`]
//! are the spaces the accept names, each with its NoCentralDB role; once the accept added the
//! session, [`Prepared::record`] writes its `spaceMember` record in each of them, with the role and
//! a free tag.

use nocentraldb::{MemberId, Role, Space};

use super::ad_hoc;
use super::record;
use super::role_file;
use super::taken::Taken;
use super::{admin, targets, MemberError, SpaceRole};
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::space_marker;

/// The spaces a role session is accepted into, with its ad-hoc space already created.
pub struct Prepared {
    role: String,
    targets: Vec<(SpaceId, SpaceRole)>,
    ad_hoc: Space,
}

impl std::fmt::Debug for Prepared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Prepared")
            .field("role", &self.role)
            .field("targets", &self.targets)
            .field("ad_hoc", &SpaceId(self.ad_hoc.id()))
            .finish()
    }
}

/// Prepares the spaces of a session of `role`: `None` when the working tree has no role file for
/// it, or `opened` no working tree, so the session is paired as an agent alone and added later
/// with `nxs member add`.
pub async fn prepare(opened: &Opened, role: &str) -> Result<Option<Prepared>, MemberError> {
    let root = opened.checkout().map(|c| c.path.as_path());
    match role_file::role_file(root, role) {
        Ok(Some(_)) => {}
        Ok(None) | Err(MemberError::NoRoleFile { .. } | MemberError::NoWorkingTree { .. }) => {
            return Ok(None)
        }
        Err(e) => return Err(e),
    }
    let targets = targets(opened, role)?;
    for (_, space, _) in &targets {
        admin(space).await?;
    }
    Taken::read(opened.db(), targets.iter().map(|(_, space, _)| *space))
        .await?
        .any_free()?;
    let ad_hoc = match ad_hoc::unused(opened).await? {
        Some(space) => space,
        None => space_marker::create_ad_hoc(opened.db()).await?,
    };
    Ok(Some(Prepared {
        role: role.to_owned(),
        targets: targets
            .into_iter()
            .map(|(id, _, space_role)| (id, space_role))
            .collect(),
        ad_hoc,
    }))
}

impl Prepared {
    /// The spaces the accept names, each with the session's NoCentralDB role there: the open spaces
    /// its role belongs in, then its ad-hoc space as a reader.
    pub fn spaces(&self) -> Vec<(SpaceId, Role)> {
        self.targets
            .iter()
            .map(|(id, space_role)| (*id, space_role.sdk()))
            .chain(std::iter::once((SpaceId(self.ad_hoc.id()), Role::Reader)))
            .collect()
    }

    /// Writes the `spaceMember` record of `member`, which the accept added to [`Prepared::spaces`],
    /// in each of them, with the role and one free tag, the same in every space.
    pub async fn record(&self, opened: &Opened, member: MemberId) -> Result<(), MemberError> {
        let open: Vec<(SpaceId, &Space)> = self
            .targets
            .iter()
            .map(|(id, _)| {
                let space = opened.spaces().iter().find(|(open, _)| open == id);
                match space {
                    Some((_, Some(space))) => Ok((*id, space)),
                    _ => Err(MemberError::NotHeld { space: *id }),
                }
            })
            .collect::<Result<_, _>>()?;
        let taken = Taken::read(opened.db(), open.iter().map(|(_, space)| *space)).await?;
        let tag = taken.choose(None, None, member)?;
        for (id, space) in &open {
            record::write(opened, id, space, member, &self.role, None, Some(&tag)).await?;
        }
        record::write_held(opened, &self.ad_hoc, member, &self.role, None, Some(&tag)).await
    }
}
