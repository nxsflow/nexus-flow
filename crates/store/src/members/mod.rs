//! The members of a repository's spaces (RFC 0001, "Members", "The role record", "Roles in a
//! space"): adding one from its invitation with its `spaceMember` record, removing one, and
//! listing the current members with their records.
//!
//! **Adding.** `add` adds the invitation's member to every open space its role belongs in, as
//! "Roles in a space" gives it ([`space_role`]): the repository space, and the coordination space
//! for every role but a role session's and the migration member's. In each it adds the member and
//! then writes its `spaceMember` record, or rewrites the one a member added before still has. The
//! record carries the member's ticket tag (RFC 0002, "Ticket ids"), the same in every space: the
//! one `--tag` names, or a free one ([`taken`] says which). It checks first that a session's role
//! names its file in `factory/roles/` of the working tree (RFC 0006, "The factory's files"), that
//! this member is an admin of each of those spaces, that each is held, that the new member is in
//! none of them, and that the tag can be given, so a refusal changes nothing.
//!
//! A member already in the repository space with the same role is added again instead
//! ([`readd`]): to the spaces it belongs in and is missing from, such as a coordination space the
//! repository joined after pm was added, with its tag and without a second record (NXS-652). With
//! another role it is refused.
//!
//! A member whose role names a role file, a role session, also gets an ad-hoc space of its own
//! in the same command ([`ad_hoc`]): this member creates it, is its admin, adds the session there
//! as a reader and writes the same record there (RFC 0001, "Roles in a space"; NXS-342).
//!
//! **Removing.** `remove` removes a member from every open space it is a member of, after the same
//! checks, and from every ad-hoc space this member gave it. Its record stays: who wrote what stays readable after its member is gone (RFC 0001,
//! "Who decided").
//!
//! **Pairing.** `pair` answers an agent's pairing request with this device's account, so pm
//! becomes an agent of it before it is added (RFC 0001, "Starting pm").
//!
//! **A paired device.** `paired` writes the record of a device `crate::device_join::pair` paired,
//! in each space NoCentralDB added it to, with the pairing device's role (RFC 0001, "Joining a
//! further device").
//!
//! **Listing.** `list` gives the repository space's current members in member-id order, each with
//! its kind and account from its certificate and its role, ticket and tag from its record, and
//! whether another current member holds the same tag. The device that created the space has the
//! record `nxs init` wrote, with role `owner` (`owner`). A member without a record, such as the
//! device that created a space before `nxs init` wrote one, has its role, ticket and tag `None`.

use std::fmt;
use std::path::PathBuf;
use std::str::FromStr;

use nocentraldb::{
    AddMember, Db, Error as SdkError, ErrorCode, Fingerprint, Invitation, MemberId, MemberInfo,
    ObjectId, Space,
};

use crate::id::SpaceId;
use crate::opened::Opened;
use crate::space_kind::{SpaceKind, WrongSpace};
use crate::write::WriteError;

pub(crate) mod ad_hoc;
pub(crate) mod factory;
pub(crate) mod own;
mod owner;
mod pair;
pub(crate) mod paired;
pub mod prime_block;
mod readd;
pub(crate) mod record;
mod retag;
pub(crate) mod role_file;
mod roles;
pub mod session;
mod session_role;
pub mod tags;
mod taken;

pub(crate) use owner::write as write_owner;
pub use owner::OWNER;
pub use pair::pair;
pub use retag::retag;
pub use roles::{factory_role, space_role, SpaceRole};
pub use session_role::{session_role, SessionRole};

use tags::Tag;
use taken::Taken;

/// What a member is, from its certificate (NoCentralDB's `MemberKind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MemberKind {
    /// A person's device.
    Device,
    /// An agent, such as pm, paired into a person's account.
    Agent,
    /// A sub-agent, such as a role session, certified by its parent agent.
    SubAgent,
}

impl MemberKind {
    /// The kind as `nxs member list` prints it.
    pub fn as_str(self) -> &'static str {
        match self {
            MemberKind::Device => "device",
            MemberKind::Agent => "agent",
            MemberKind::SubAgent => "subAgent",
        }
    }
}

/// A reference to the ticket a session was started on: the space and the object id of its
/// target, written `<space id>/<object id>`, as RFC 0002 writes the target of a reference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TicketRef {
    pub space: SpaceId,
    pub object: ObjectId,
}

impl fmt::Display for TicketRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", self.space, self.object)
    }
}

impl FromStr for TicketRef {
    type Err = MemberError;

    fn from_str(text: &str) -> Result<Self, MemberError> {
        let not = || MemberError::NotATicket {
            text: text.to_owned(),
        };
        let (space, object) = text.split_once('/').ok_or_else(not)?;
        Ok(TicketRef {
            space: space.parse().map_err(|_| not())?,
            object: object.parse().map_err(|_| not())?,
        })
    }
}

/// One current member of a space, with its role record (RFC 0001, "Public surfaces this RFC
/// brings", `nxs member list`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// The NoCentralDB member id, as 64 lowercase hex digits.
    pub member: String,
    /// Whether it is a device, an agent or a sub-agent.
    pub kind: MemberKind,
    /// The role its `spaceMember` record gives it; `None` when it has none.
    pub role: Option<String>,
    /// The ticket its record names, for a session started on one.
    pub ticket: Option<TicketRef>,
    /// The member that signed a sub-agent's certificate; `None` for a device or an agent.
    pub parent: Option<String>,
    /// Its ticket tag, such as `ka`, as its record holds it; `None` when it has none.
    pub tag: Option<String>,
    /// Whether another current member holds the same tag, as two inviters picking offline at
    /// once can leave it (RFC 0002, "Two members with one tag").
    pub tag_shared: bool,
    /// The fingerprint of the account its certificate chain leads to: twelve blocks of five
    /// digits, as a person compares it.
    pub account: String,
    /// The identity of that account, 64 lowercase hex digits, by which a relay's allowlist admits
    /// it (NoCentralDB RFC 0015), when it is this device's own account; `None` for another's,
    /// which NoCentralDB does not tell a member.
    pub account_identity: Option<String>,
}

/// Why a member could not be added, removed or listed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemberError {
    /// The text is not an invitation.
    NotAnInvitation { message: String },
    /// The text is not a member id.
    NotAMemberId { text: String },
    /// The text is not a reference to a ticket.
    NotATicket { text: String },
    /// The role is empty.
    EmptyRole,
    /// A session's role does not match `^[a-z][a-z0-9-]{0,62}$`.
    NotARoleName { role: String },
    /// A session's role cannot be checked: the database is open on a space without a checkout.
    NoWorkingTree { role: String },
    /// A session's role names no file in `factory/roles/` of the working tree.
    NoRoleFile { role: String, path: PathBuf },
    /// The text is not a tag.
    NotATag { text: String },
    /// A current member holds the tag.
    TagHeld { tag: String },
    /// Current members hold every tag.
    NoFreeTag,
    /// A space the change needs is named but not held yet: this database has not synced it.
    NotHeld { space: SpaceId },
    /// The space named as the repository's coordination space is no coordination space, or the
    /// role joins none (NXS-659).
    NotACoordination { space: SpaceId },
    /// This member is not an admin of a space the change needs.
    NotAdmin { space: SpaceId },
    /// The new member is already a member of the repository space, with another role than the one
    /// given, or without a record, or a `--tag` other than its own was given.
    AlreadyMember { space: SpaceId },
    /// The member is a member of none of the open spaces.
    NotFound { member: String },
    /// NoCentralDB does not let this member do it, such as a device adding a sub-agent.
    NotAllowed { message: String },
    /// The invitation's account is new to this device, and a person has not compared its
    /// fingerprint.
    UnknownAccount { message: String },
    /// The fingerprint a person passed is not the one of the invitation's account.
    FingerprintMismatch,
    /// NoCentralDB refused a value, such as a certificate that does not hold or this member
    /// removing itself.
    Invalid { message: String },
    /// The record may not be written into this space.
    WrongSpace(WrongSpace),
    /// The database failed.
    Database { message: String },
}

impl fmt::Display for MemberError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MemberError::NotAnInvitation { message } => write!(f, "not an invitation: {message}"),
            MemberError::NotAMemberId { text } => {
                write!(
                    f,
                    "{text:?} is not a member id: one is 64 lowercase hex digits"
                )
            }
            MemberError::NotATicket { text } => write!(
                f,
                "{text:?} is not a reference to a ticket: one is <space id>/<object id>"
            ),
            MemberError::EmptyRole => f.write_str("the role is empty"),
            MemberError::NotARoleName { role } => write!(
                f,
                "{role:?} is not a role name: one matches ^[a-z][a-z0-9-]{{0,62}}$"
            ),
            MemberError::NoWorkingTree { role } => write!(
                f,
                "the role {role} names a file in factory/roles/, and this space was opened without a checkout to read it from"
            ),
            MemberError::NoRoleFile { role, path } => write!(
                f,
                "the role {role} has no role file: {} is missing",
                path.display()
            ),
            MemberError::NotATag { text } => write!(
                f,
                "{text:?} is not a tag: one is two characters matching ^[a-z][a-z0-9]$"
            ),
            MemberError::TagHeld { tag } => {
                write!(f, "the tag {tag} is held by a current member of the space")
            }
            MemberError::NoFreeTag => f.write_str(
                "every one of the 936 tags is in use; remove a member to free one",
            ),
            MemberError::NotHeld { space } => write!(
                f,
                "this device does not hold the space {space} yet; sync it with nxs sync first"
            ),
            MemberError::NotAdmin { space } => write!(
                f,
                "only an admin of the space {space} adds or removes its members"
            ),
            MemberError::NotACoordination { space } => write!(
                f,
                "the space {space} named as the coordination is no coordination space: name the repository's coordination space, or none"
            ),
            MemberError::AlreadyMember { space } => {
                write!(
                    f,
                    "the invited member is already a member of the space {space} with another role or tag"
                )
            }
            MemberError::NotFound { member } => {
                write!(f, "{member} is not a member of this repository's spaces")
            }
            MemberError::FingerprintMismatch => f.write_str(
                "the fingerprint does not match the invitation's account; compare it with the other developer again, by a second channel",
            ),
            MemberError::NotAllowed { message }
            | MemberError::UnknownAccount { message }
            | MemberError::Invalid { message }
            | MemberError::Database { message } => f.write_str(message),
            MemberError::WrongSpace(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for MemberError {}

impl From<WriteError> for MemberError {
    fn from(e: WriteError) -> Self {
        match e {
            WriteError::WrongSpace(e) => MemberError::WrongSpace(e),
            WriteError::NotOpen(space) | WriteError::NotHeld(space) => {
                MemberError::NotHeld { space }
            }
            WriteError::WriteOnce(e) => MemberError::Invalid {
                message: e.to_string(),
            },
            WriteError::MoveOnly(e) => MemberError::Invalid {
                message: e.to_string(),
            },
            e @ WriteError::ReadingOpen => MemberError::Invalid {
                message: e.to_string(),
            },
            WriteError::MergeOnly(e) => MemberError::Invalid {
                message: e.to_string(),
            },
            WriteError::Marker(e) => MemberError::Invalid {
                message: e.to_string(),
            },
            WriteError::Origin(e) => MemberError::Invalid {
                message: e.to_string(),
            },
            WriteError::FactoryChange(e) => MemberError::Invalid {
                message: e.to_string(),
            },
            WriteError::FactoryRecord(e) => MemberError::Invalid {
                message: e.to_string(),
            },
            WriteError::GoalMoveIsOneWay(e) => MemberError::Invalid {
                message: e.to_string(),
            },
            WriteError::Database(e) => e.into(),
        }
    }
}

impl From<SdkError> for MemberError {
    fn from(e: SdkError) -> Self {
        let message = e.to_string();
        match e.code() {
            ErrorCode::NotAllowed | ErrorCode::NotMember => MemberError::NotAllowed { message },
            ErrorCode::UnknownAccount => MemberError::UnknownAccount { message },
            ErrorCode::InvalidValue | ErrorCode::InvalidCertificate | ErrorCode::LastAdmin => {
                MemberError::Invalid { message }
            }
            _ => MemberError::Database { message },
        }
    }
}

/// Adds the member of `invitation` to the open spaces its `role` belongs in, each with its
/// `spaceMember` record naming `role`, `ticket` and its tag, `tag` or a free one, and returns it
/// as the repository space lists it. `fingerprint` is the invitation's account fingerprint as a
/// person compared it (RFC 0001, "Adding another developer's device"): a member of an account
/// this device does not know is added only with it, and a fingerprint that does not match the
/// invitation's is refused, whether or not the account is known.
pub async fn add(
    opened: &Opened,
    invitation: &str,
    role: &str,
    ticket: Option<&str>,
    tag: Option<&str>,
    fingerprint: Option<&str>,
) -> Result<Member, MemberError> {
    opened.writable()?;
    let parsed: Invitation =
        invitation
            .trim()
            .parse()
            .map_err(|e: SdkError| MemberError::NotAnInvitation {
                message: e.to_string(),
            })?;
    let confirmed = fingerprint
        .map(|given| confirmed(&parsed, given))
        .transpose()?;
    let role = role.trim();
    if role.is_empty() {
        return Err(MemberError::EmptyRole);
    }
    role_file::role_file(opened.checkout().map(|c| c.path.as_path()), role)?;
    let ticket = ticket.map(str::parse::<TicketRef>).transpose()?;
    let named = tag.map(parse_tag).transpose()?;
    let targets = targets(opened, role).await?;
    for target in &targets {
        admin(&target.space).await?;
    }
    // A member already in the repository space with this role is added to the spaces it is
    // missing from (NXS-652); with another role it is refused.
    if let Some(existing) = readd::same_role(opened, &targets, parsed.member(), role).await? {
        return readd::add(
            opened,
            &targets,
            &parsed,
            confirmed,
            parsed.member(),
            role,
            named,
            existing,
        )
        .await;
    }
    let taken = Taken::read(
        opened.db(),
        targets.iter().filter(|t| t.open).map(|t| &t.space),
    )
    .await?;
    match named {
        Some(tag) => taken.check(tag)?,
        None => taken.any_free()?,
    }
    // The member's id is read from the first space once the member is added there. A member
    // already in the repository space was added again above; one a coordination admin already
    // added there keeps that membership and gets its record.
    let mut added: Option<(MemberId, Tag)> = None;
    for Target {
        id,
        space,
        role: space_role,
        open,
    } in &targets
    {
        let before = ids(space).await?;
        let options = AddMember {
            role: space_role.sdk(),
            fingerprint: confirmed,
        };
        let (member, tag) = match (space.members().add(&parsed, options).await, added) {
            (Ok(_), Some(added)) => added,
            (Ok(_), None) => {
                let member = new_member(space, &before).await?;
                let own = record::read(opened.db(), space, member).await?;
                let own = own.and_then(|r| r.tag);
                (member, taken.choose(named, own.as_deref(), member)?)
            }
            (Err(e), Some(added)) if e.code() == ErrorCode::AlreadyMember => added,
            (Err(e), None) if e.code() == ErrorCode::AlreadyMember => {
                return Err(MemberError::AlreadyMember { space: *id })
            }
            (Err(e), _) => return Err(e.into()),
        };
        if *open {
            record::write(opened, id, space, member, role, ticket.as_ref(), Some(&tag)).await?;
        } else {
            record::write_held(opened, space, member, role, ticket.as_ref(), None).await?;
        }
        added = Some((member, tag));
    }
    let (member, tag) = added.expect("the repository space is always a target");
    if !role_file::is_frame_role(role) {
        ad_hoc::create(
            opened,
            &parsed,
            confirmed,
            member,
            role,
            ticket.as_ref(),
            &tag,
        )
        .await?;
    }
    listed(opened.db(), &targets[0].space, member).await
}

/// The fingerprint of `invitation`'s account, when `given` names it. The two are compared
/// without their whitespace, so the twelve blocks may be passed with or without spaces. A
/// mismatch does not show the invitation's fingerprint, which a person must compare, not copy.
fn confirmed(invitation: &Invitation, given: &str) -> Result<Fingerprint, MemberError> {
    let fingerprint = invitation.fingerprint();
    let digits = |text: &str| -> String { text.split_whitespace().collect() };
    if digits(given) == digits(&fingerprint.to_string()) {
        Ok(fingerprint)
    } else {
        Err(MemberError::FingerprintMismatch)
    }
}

/// A member's role record in one space, with what a session's record adds (RFC 0011, "The role
/// record"), and the member's NoCentralDB role there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRecord {
    pub role: Option<String>,
    pub tag: Option<String>,
    /// When the member that added the session wrote the record, RFC 3339 in UTC to the second.
    pub added: Option<String>,
    /// The name the session's sign-in showed, RFC 0011's `session_name`.
    pub session_name: Option<String>,
    /// `reader`, `writer` or `admin`; `None` for a member no longer in the space.
    pub access: Option<String>,
}

/// The record of `member`, 64 hex digits, in the space `space` the database holds, open or not;
/// `None` when the space holds none for it.
pub async fn record_of(
    opened: &Opened,
    space: SpaceId,
    member: &str,
) -> Result<Option<SessionRecord>, MemberError> {
    let id: MemberId = member.parse().map_err(|_| MemberError::NotAMemberId {
        text: member.to_owned(),
    })?;
    let Some(held) = opened.copy(&space).await? else {
        return Err(MemberError::NotHeld { space });
    };
    let Some([role, tag, added, session_name]) =
        record::session_fields(opened.db(), &held, id).await?
    else {
        return Ok(None);
    };
    let access = held
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.id == id)
        .and_then(|m| m.role)
        .map(|role| match role {
            nocentraldb::Role::Reader => "reader",
            nocentraldb::Role::Writer => "writer",
            nocentraldb::Role::Admin => "admin",
        })
        .map(str::to_owned);
    Ok(Some(SessionRecord {
        role,
        tag,
        added,
        session_name,
        access,
    }))
}

/// Removes `member` from every open space it is a member of, and returns it as the first of
/// them listed it. Its `spaceMember` records stay.
pub async fn remove(opened: &Opened, member: &str) -> Result<Member, MemberError> {
    opened.writable()?;
    let (id, spaces) = spaces_of(opened, member).await?;
    let (_, first) = spaces[0];
    let removed = listed(opened.db(), first, id).await?;
    for (_, space) in &spaces {
        space.members().remove(id).await?;
    }
    ad_hoc::remove(opened, id).await?;
    Ok(removed)
}

/// The tag the `spaceMember` record of `member` carries in the repository space, removed members
/// included, whose records stay.
pub(crate) async fn tag_of(opened: &Opened, member: &str) -> Result<Option<String>, MemberError> {
    let Some((_, Some(space))) = opened.spaces().first() else {
        return Ok(None);
    };
    Ok(record::tags(opened.db(), space)
        .await?
        .into_iter()
        .find(|(id, _)| id == member)
        .and_then(|(_, tag)| tag.map(|t| t.to_string())))
}

/// The member id `member` and the open spaces it is a current member of, at least one, after
/// checking that this member is an admin of each.
pub(crate) async fn spaces_of<'a>(
    opened: &'a Opened,
    member: &str,
) -> Result<(MemberId, Vec<(SpaceId, &'a Space)>), MemberError> {
    let id: MemberId = member.parse().map_err(|_| MemberError::NotAMemberId {
        text: member.to_owned(),
    })?;
    let mut spaces = Vec::new();
    for (space_id, space) in opened.spaces() {
        let Some(space) = space else { continue };
        if ids(space).await?.contains(&id) {
            spaces.push((*space_id, space));
        }
    }
    if spaces.is_empty() {
        return Err(MemberError::NotFound {
            member: member.to_owned(),
        });
    }
    for (_, space) in &spaces {
        admin(space).await?;
    }
    Ok((id, spaces))
}

/// The id of the member the opened database is, 64 hex digits, as an invitation and a pairing
/// request name it; a member waiting to be paired has it already. It needs no space and no sync.
pub fn member_id(opened: &Opened) -> String {
    opened.db().member().to_string()
}

/// The identity of the account the opened database belongs to, as a relay's allowlist names it:
/// 64 lowercase hex digits. `None` for a database that holds no account, such as a device still
/// waiting to be paired. It needs no space and no sync.
pub fn account_identity(opened: &Opened) -> Option<String> {
    opened.db().account().identity()
}

/// The current members of the repository space, in member-id order, with their records. A
/// repository space the database does not hold yet has none.
pub async fn list(opened: &Opened) -> Result<Vec<Member>, MemberError> {
    match opened.spaces().first() {
        Some((_, Some(space))) => list_in(opened.db(), space).await,
        _ => Ok(Vec::new()),
    }
}

/// The current members of `space`, in member-id order, with their records.
pub(crate) async fn list_in(db: &Db, space: &Space) -> Result<Vec<Member>, MemberError> {
    let own = Own {
        account: db.invitation().await.fingerprint().to_string(),
        identity: db.account().identity(),
    };
    let mut members = Vec::new();
    for info in space.members().list().await? {
        members.push(member(db, space, &info, &own).await?);
    }
    let holders = |tag: &str| {
        members
            .iter()
            .filter(|m| m.tag.as_deref() == Some(tag))
            .count()
    };
    let shared: Vec<bool> = members
        .iter()
        .map(|m| m.tag.as_deref().is_some_and(|tag| holders(tag) > 1))
        .collect();
    for (member, shared) in members.iter_mut().zip(shared) {
        member.tag_shared = shared;
    }
    Ok(members)
}

/// `text` as a tag.
pub(crate) fn parse_tag(text: &str) -> Result<Tag, MemberError> {
    text.parse().map_err(|_| MemberError::NotATag {
        text: text.to_owned(),
    })
}

/// A space a member is added to, with the role it gets there.
pub(crate) struct Target {
    pub(crate) id: SpaceId,
    pub(crate) space: Space,
    pub(crate) role: SpaceRole,
    /// Whether it is one of the open spaces, whose writes take its configured kind. A factory
    /// space is not: it is held, and its record carries no tag.
    pub(crate) open: bool,
}

/// The spaces `role` belongs in, each with the role it gets there: among the open ones, the
/// repository space first, as `Opened` holds it, then the factory spaces those open spaces name
/// (RFC 0013, "Members and roles in the factory space"). A space it belongs in that is not held is
/// refused; an open space that names no factory space adds none.
pub(crate) async fn targets(opened: &Opened, role: &str) -> Result<Vec<Target>, MemberError> {
    let mut targets = Vec::new();
    for (id, space) in opened.spaces() {
        let Some(kind) = opened.kind(id) else {
            continue;
        };
        let Some(space_role) = space_role(role, kind) else {
            continue;
        };
        match space {
            Some(space) => targets.push(Target {
                id: *id,
                space: space.clone(),
                role: space_role,
                open: true,
            }),
            None => return Err(MemberError::NotHeld { space: *id }),
        }
    }
    for (id, space) in opened.spaces() {
        let (Some(kind), Some(space)) = (opened.kind(id), space) else {
            continue;
        };
        if let Some(target) = factory_target(opened, space, kind, role).await? {
            targets.push(target);
        }
    }
    if targets.is_empty() {
        let space = opened.spaces().first().map(|(id, _)| *id);
        return Err(match space {
            Some(space) => MemberError::NotHeld { space },
            None => MemberError::Database {
                message: "no repository space is open".to_owned(),
            },
        });
    }
    Ok(targets)
}

/// The factory space the held space `space`, of kind `kind`, names, with the role `role` gets
/// there; `None` when `role` gets none, or `space` names no factory space. One the database does
/// not hold is refused.
pub(crate) async fn factory_target(
    opened: &Opened,
    space: &Space,
    kind: SpaceKind,
    role: &str,
) -> Result<Option<Target>, MemberError> {
    let Some(factory_role) = factory_role(role, kind) else {
        return Ok(None);
    };
    let Some(factory) = crate::factory::record::read_held(opened, space).await? else {
        return Ok(None);
    };
    let Some(held) = opened.copy(&factory).await? else {
        return Err(MemberError::NotHeld { space: factory });
    };
    Ok(Some(Target {
        id: factory,
        space: held,
        role: factory_role,
        open: false,
    }))
}

/// Refuses unless this database's member is an admin of `space`.
/// Whether this member is an admin of the first space `opened` holds, its repository space in a
/// checkout: whether it may add a member there, as a run of the move does (RFC 0008, "The
/// command", `not_admin`). `false` when it holds no space.
pub async fn is_admin(opened: &Opened) -> Result<bool, MemberError> {
    match opened.spaces().first() {
        Some((_, Some(space))) => match admin(space).await {
            Ok(()) => Ok(true),
            Err(MemberError::NotAdmin { .. }) => Ok(false),
            Err(e) => Err(e),
        },
        _ => Ok(false),
    }
}

pub(crate) async fn admin(space: &Space) -> Result<(), MemberError> {
    let me = space
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self);
    match me.and_then(|m| m.role) {
        Some(nocentraldb::Role::Admin) => Ok(()),
        _ => Err(MemberError::NotAdmin {
            space: SpaceId(space.id()),
        }),
    }
}

/// The ids of the current members of `space`.
pub(crate) async fn ids(space: &Space) -> Result<Vec<MemberId>, MemberError> {
    Ok(space
        .members()
        .list()
        .await?
        .into_iter()
        .map(|m| m.id)
        .collect())
}

/// The one member of `space` that is not among `before`.
async fn new_member(space: &Space, before: &[MemberId]) -> Result<MemberId, MemberError> {
    ids(space)
        .await?
        .into_iter()
        .find(|id| !before.contains(id))
        .ok_or_else(|| MemberError::Database {
            message: "the added member is not listed".to_owned(),
        })
}

/// `member` as `space` lists it, with its record.
async fn listed(db: &Db, space: &Space, member: MemberId) -> Result<Member, MemberError> {
    let member = member.to_string();
    list_in(db, space)
        .await?
        .into_iter()
        .find(|m| m.member == member)
        .ok_or(MemberError::NotFound { member })
}

/// This device's own account: its fingerprint and its identity.
struct Own {
    account: String,
    identity: Option<String>,
}

/// The member `info` describes, with its record in `space`.
async fn member(
    db: &Db,
    space: &Space,
    info: &MemberInfo,
    own: &Own,
) -> Result<Member, MemberError> {
    let record = record::read(db, space, info.id).await?;
    let account = info.account.to_string();
    let account_identity = if account == own.account {
        own.identity.clone()
    } else {
        None
    };
    Ok(Member {
        member: info.id.to_string(),
        kind: kind(info.kind),
        role: record.as_ref().and_then(|r| r.role.clone()),
        ticket: record.as_ref().and_then(|r| r.ticket),
        parent: None,
        tag: record.and_then(|r| r.tag),
        tag_shared: false,
        account,
        account_identity,
    })
}

pub(crate) fn kind(kind: nocentraldb::MemberKind) -> MemberKind {
    match kind {
        nocentraldb::MemberKind::Agent => MemberKind::Agent,
        nocentraldb::MemberKind::SubAgent => MemberKind::SubAgent,
        _ => MemberKind::Device,
    }
}

#[cfg(test)]
pub(crate) mod tests;
