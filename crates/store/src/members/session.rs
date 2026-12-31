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
//! a free tag, and `added` and `sessionName` (RFC 0011, "The role record").
//!
//! [`prepare_in`] is the same for the browser's `addSession` (RFC 0012, "Roles: nexus-flow's and
//! NoCentralDB's"): the page names the repository space, the session joins it as admin and its
//! ad-hoc space as reader, and no role file is read, since the browser has no working tree. With
//! the repository's coordination space, the session joins it as writer, with the same tag, and
//! its factory space as reader, as `nxs member add --role pm` adds pm (NXS-659).

use nocentraldb::{MemberId, Role, Space};

use super::ad_hoc;
use super::record;
use super::record::Added;
use super::role_file;
use super::taken::Taken;
use super::{admin, factory_target, targets, MemberError, SpaceRole, Target};
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::space_kind::SpaceKind;
use crate::space_marker;

/// The spaces a role session is accepted into, with its ad-hoc space already created.
pub struct Prepared {
    role: String,
    targets: Vec<Target>,
    ad_hoc: Space,
    /// The repository's coordination space the browser named, then its factory space, if any
    /// (NXS-659): accepted after the other spaces.
    coordination: Vec<Target>,
    /// The spaces whose record carries the session's tag, whether or not they are open: every
    /// space its role belongs in, but no factory space (NXS-659).
    tagged: Vec<SpaceId>,
}

impl std::fmt::Debug for Prepared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let targets: Vec<_> = self.targets.iter().map(|t| (t.id, t.role)).collect();
        f.debug_struct("Prepared")
            .field("role", &self.role)
            .field("targets", &targets)
            .field("ad_hoc", &SpaceId(self.ad_hoc.id()))
            .field(
                "coordination",
                &self
                    .coordination
                    .iter()
                    .map(|t| (t.id, t.role))
                    .collect::<Vec<_>>(),
            )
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
    let targets = targets(opened, role).await?;
    let tagged = targets.iter().filter(|t| t.open).map(|t| t.id).collect();
    Ok(Some(
        prepared(opened, role, targets, Vec::new(), tagged).await?,
    ))
}

/// Prepares the spaces of a session of `role` that the browser adds: the repository space `space`,
/// which the database must hold, as admin, and the session's ad-hoc space as reader; with
/// `coordination`, the repository's coordination space as writer and its factory space as reader
/// too (NXS-659). The coordination must be held and marked a coordination space
/// ([`MemberError::NotACoordination`]), and this member an admin there.
pub async fn prepare_in(
    opened: &Opened,
    role: &str,
    space: SpaceId,
    coordination: Option<SpaceId>,
) -> Result<Prepared, MemberError> {
    let Some(held) = opened.copy(&space).await? else {
        return Err(MemberError::NotHeld { space });
    };
    let open = opened
        .spaces()
        .iter()
        .any(|(id, held)| *id == space && held.is_some());
    let factory = factory_target(opened, &held, SpaceKind::Repository, role).await?;
    let target = Target {
        id: space,
        role: SpaceRole::Admin,
        space: held,
        open,
    };
    let coordination = match coordination {
        Some(id) => coordination_targets(opened, role, id).await?,
        None => Vec::new(),
    };
    // The repository space and the coordination carry the tag also while the page's database
    // holds them without having opened them, since pm writes under it there.
    let tagged = std::iter::once(space)
        .chain(coordination.first().map(|t| t.id))
        .collect();
    prepared(
        opened,
        role,
        std::iter::once(target).chain(factory).collect(),
        coordination,
        tagged,
    )
    .await
}

/// The coordination space `id` the browser named, as the writer target of a session of `role`,
/// then its factory space; refused unless the database holds it and its markers name it a
/// coordination space.
async fn coordination_targets(
    opened: &Opened,
    role: &str,
    id: SpaceId,
) -> Result<Vec<Target>, MemberError> {
    let Some(held) = opened.copy(&id).await? else {
        return Err(MemberError::NotHeld { space: id });
    };
    match space_marker::read_held(opened, &held).await? {
        space_marker::Marked::Kind(SpaceKind::Coordination) => {}
        _ => return Err(MemberError::NotACoordination { space: id }),
    }
    let Some(space_role) = super::roles::space_role(role, SpaceKind::Coordination) else {
        return Err(MemberError::NotACoordination { space: id });
    };
    let open = opened
        .spaces()
        .iter()
        .any(|(open, held)| *open == id && held.is_some());
    let factory = factory_target(opened, &held, SpaceKind::Coordination, role).await?;
    let target = Target {
        id,
        role: space_role,
        space: held,
        open,
    };
    Ok(std::iter::once(target).chain(factory).collect())
}

/// Checks that this member is an admin of each of `targets` and a tag is free there, and takes or
/// creates the session's ad-hoc space.
async fn prepared(
    opened: &Opened,
    role: &str,
    targets: Vec<Target>,
    coordination: Vec<Target>,
    tagged: Vec<SpaceId>,
) -> Result<Prepared, MemberError> {
    opened.writable()?;
    for target in targets.iter().chain(&coordination) {
        admin(&target.space).await?;
    }
    Taken::read(
        opened.db(),
        targets
            .iter()
            .chain(&coordination)
            .filter(|t| tagged.contains(&t.id))
            .map(|t| &t.space),
    )
    .await?
    .any_free()?;
    let ad_hoc = match ad_hoc::unused(opened).await? {
        Some(space) => space,
        None => space_marker::create_ad_hoc(opened.db()).await?,
    };
    Ok(Prepared {
        role: role.to_owned(),
        targets,
        ad_hoc,
        coordination,
        tagged,
    })
}

impl Prepared {
    /// The spaces the accept names, each with the session's NoCentralDB role there: the spaces its
    /// role belongs in, then its ad-hoc space as a reader, then the factory spaces its role reads
    /// (RFC 0013), so the ad-hoc space keeps its place after the spaces of its role, and last the
    /// coordination the browser named and its factory space.
    pub fn spaces(&self) -> Vec<(SpaceId, Role)> {
        let of = |tagged: bool| {
            self.targets
                .iter()
                .filter(move |t| self.tagged.contains(&t.id) == tagged)
                .map(|t| (t.id, t.role.sdk()))
        };
        of(true)
            .chain(std::iter::once((SpaceId(self.ad_hoc.id()), Role::Reader)))
            .chain(of(false))
            .chain(self.coordination.iter().map(|t| (t.id, t.role.sdk())))
            .collect()
    }

    /// Writes the `spaceMember` record of `member`, which the accept added to [`Prepared::spaces`],
    /// in each of them, with the role, one free tag, the same in every space, the time it is
    /// written as `added`, and `session_name` as `sessionName` when the caller knows it.
    pub async fn record(
        &self,
        opened: &Opened,
        member: MemberId,
        session_name: Option<&str>,
    ) -> Result<(), MemberError> {
        let taken = Taken::read(
            opened.db(),
            self.targets
                .iter()
                .chain(&self.coordination)
                .filter(|t| self.tagged.contains(&t.id))
                .map(|t| &t.space),
        )
        .await?;
        let tag = taken.choose(None, None, member)?;
        let added = Added {
            at: crate::tickets::time::now(),
            session_name: session_name.map(str::to_owned),
        };
        // A factory space carries no tag; every other space does, open or not.
        for target in self.targets.iter().chain(&self.coordination) {
            let id = target.open.then_some(&target.id);
            let tag = self.tagged.contains(&target.id).then_some(&tag);
            record::write_added(opened, id, &target.space, member, &self.role, tag, &added).await?;
        }
        record::write_added(
            opened,
            None,
            &self.ad_hoc,
            member,
            &self.role,
            Some(&tag),
            &added,
        )
        .await
    }
}
