//! Proposals of a change to a rule (RFC 0013, "Changing a rule"): a `factoryProposal` lives in
//! the repository space, which every writer of it may write, coders included. [`propose`] writes
//! one open, against the version of its target as it stands, with a key in the ticket-key form
//! that shares the proposer's tag counter with the tickets of the space; [`proposals`] lists them,
//! oldest first; [`proposal`] shows one with its diff against the current text. [`decline`] sets
//! `declined` with the reason, on a person's device only, and [`withdraw`] sets `withdrawn`, by the
//! proposer only. Only an open proposal changes, and a proposal is never deleted. Accepting one
//! writes into the factory space ([`super::change`]).

use std::fmt;

use nocentraldb::{MemberId, Object, Reference, Space, Value};

use super::copy;
use super::diff;
use super::prime;
use super::read::{self, ReadError};
use super::text::{self, field, file_form, valid_role, Target};
use crate::id::SpaceId;
use crate::members::prime_block;
use crate::members::{self, MemberKind};
use crate::opened::Opened;
use crate::space_kind::WrongSpace;
use crate::tickets::keys::mint;
use crate::tickets::keys::{self, KeyError, TICKETS};
use crate::tickets::time;
use crate::write::WriteError;

/// The collection of proposals.
pub const COLLECTION: &str = "factoryProposal";

/// A proposal to write, as `nxs factory propose` gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewProposal {
    /// What it changes, as a proposal's `target` writes it: a part, `genesis`, `role:<name>` or
    /// `retire-role:<name>`.
    pub target: String,
    /// The whole proposed text as Markdown, a role's with its `prime` block as front matter;
    /// ignored for a retirement.
    pub markdown: String,
    /// Why, in one paragraph.
    pub why: String,
    /// The ticket it comes from, by key or object id.
    pub ticket: Option<String>,
}

/// Where a proposal stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProposalStatus {
    Open,
    Accepted,
    Declined,
    Withdrawn,
}

impl ProposalStatus {
    /// Every status, in the model's order.
    pub const ALL: [ProposalStatus; 4] = [
        ProposalStatus::Open,
        ProposalStatus::Accepted,
        ProposalStatus::Declined,
        ProposalStatus::Withdrawn,
    ];

    pub fn as_str(self) -> &'static str {
        match self {
            ProposalStatus::Open => "open",
            ProposalStatus::Accepted => "accepted",
            ProposalStatus::Declined => "declined",
            ProposalStatus::Withdrawn => "withdrawn",
        }
    }

    /// The status `text` names; `None` for any other text.
    pub fn parse(text: &str) -> Option<ProposalStatus> {
        Self::ALL.into_iter().find(|s| s.as_str() == text)
    }
}

impl fmt::Display for ProposalStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// A proposal as the repository space holds it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proposal {
    pub key: String,
    pub target: String,
    /// The version of the target it was written against; `None` for a new role or a part that
    /// had no text.
    pub base_version: Option<String>,
    pub body: String,
    pub why: String,
    /// The key of the ticket it comes from.
    pub ticket: Option<String>,
    pub status: ProposalStatus,
    pub status_at: Option<String>,
    pub status_by: Option<String>,
    pub status_comment: Option<String>,
    pub created_at: String,
    pub created_by: String,
}

/// A proposal with what it changes in the text as it stands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProposalDetail {
    pub proposal: Proposal,
    /// The version of the target as it stands; `None` when it has no text, or the factory space
    /// is not held here.
    pub current_version: Option<String>,
    /// The unified diff from the text as it stands to the proposed one; `None` when the factory
    /// space is not held here.
    pub diff: Option<String>,
}

/// What a proposal targets.
pub(crate) enum Proposed {
    Text(Target),
    Retire(String),
}

impl Proposed {
    pub(crate) fn parse(target: &str) -> Result<Proposed, ProposalError> {
        let invalid = || {
            ProposalError::Read(ReadError::TargetInvalid {
                target: target.to_owned(),
            })
        };
        match target.strip_prefix("retire-role:") {
            Some(name) if valid_role(name) => Ok(Proposed::Retire(name.to_owned())),
            Some(_) => Err(invalid()),
            None => Target::parse(target)
                .map(Proposed::Text)
                .ok_or_else(invalid),
        }
    }

    /// The text it changes.
    pub(crate) fn text(&self) -> Target {
        match self {
            Proposed::Text(target) => target.clone(),
            Proposed::Retire(name) => Target::Role(name.clone()),
        }
    }
}

/// Checks `new` and writes it open into the repository space of `opened`, as one change, with a
/// key minted for it.
/// The version a proposal of `proposed` is made against: the factory space's text as it stands,
/// or for a role session that holds copies, the version of its newest copy (NXS-637), which is
/// the text the session read. A session proposes only a text it holds a copy of, since one
/// without a base would conflict at every accept.
async fn base_version(
    opened: &Opened,
    proposed: &Proposed,
) -> Result<Option<String>, ProposalError> {
    let target = proposed.text();
    if let Some(space) = prime::with_copies(opened).await? {
        let name = target.to_string();
        return match copy::newest(opened.db(), &space, &name).await? {
            Some(copy) => Ok(Some(copy.version)),
            None => Err(ProposalError::Read(ReadError::CopyMissing { target: name })),
        };
    }
    let factory = read::factory(opened).await?;
    let current = text::find(opened, &factory, &target).await?;
    if matches!(proposed, Proposed::Retire(_)) && current.is_none() {
        return Err(ProposalError::Read(ReadError::PartMissing {
            target: target.to_string(),
        }));
    }
    Ok(current.as_ref().map(text::Text::version))
}

pub async fn propose(opened: &Opened, new: NewProposal) -> Result<Proposal, ProposalError> {
    let why = new.why.trim();
    if why.is_empty() {
        return Err(ProposalError::Validation {
            message: "a proposal says why, with --why".to_owned(),
        });
    }
    let proposed = Proposed::parse(&new.target)?;
    let body = match &proposed {
        Proposed::Retire(_) => String::new(),
        Proposed::Text(target) => {
            let body = file_form(&new.markdown);
            if body.is_empty() {
                return Err(ProposalError::Empty {
                    target: new.target.clone(),
                });
            }
            if matches!(target, Target::Role(_)) {
                prime_block::parse(&new.target, &body)
                    .map_err(|e| ProposalError::InvalidPrime { message: e.message })?;
            }
            no_html(target, &body)?;
            body
        }
    };
    let base_version = base_version(opened, &proposed).await?;
    let (space_id, space) = repository(opened)?;
    let ticket = match &new.ticket {
        Some(text) => Some(keys::resolve(opened, &space_id, text).await?),
        None => None,
    };
    let (me, _) = me(space).await?;
    let key = mint::mint_among(opened, &space_id, every_key)
        .await?
        .to_string();
    let now = time::now_micros();
    let me = me.to_string();
    opened
        .write(&space_id, |w| {
            let mut values = vec![
                ("key", Value::from(key.as_str())),
                ("target", Value::from(new.target.as_str())),
                ("body", Value::from(body.as_str())),
                ("why", Value::from(why)),
                ("status", Value::from(ProposalStatus::Open.as_str())),
                ("createdAt", Value::from(now.as_str())),
                ("createdBy", Value::from(me.as_str())),
            ];
            if let Some(base) = &base_version {
                values.push(("baseVersion", Value::from(base.as_str())));
            }
            if let Some(ticket) = ticket {
                values.push(("ticket", Value::from(Reference::new(space_id.0, ticket))));
            }
            w.create(COLLECTION, values).map(drop)
        })
        .await?;
    find(opened, &key).await
}

/// The proposals of the repository space, oldest first; with `status`, only those in it.
pub async fn proposals(
    opened: &Opened,
    status: Option<ProposalStatus>,
) -> Result<Vec<Proposal>, ProposalError> {
    if matches!(status, None | Some(ProposalStatus::Open)) {
        super::change::repair(opened).await?;
    }
    let (space_id, _) = repository(opened)?;
    let objects = match status {
        Some(status) => {
            opened
                .find(
                    &space_id,
                    COLLECTION,
                    "byStatus",
                    vec![Value::from(status.as_str())],
                )
                .await?
        }
        None => {
            opened
                .find(&space_id, COLLECTION, "byCreatedAt", Vec::new())
                .await?
        }
    };
    let mut out = Vec::new();
    for object in objects.iter().filter(|o| !o.deleted()) {
        out.push(proposal_of(opened, &space_id, object).await?);
    }
    out.sort_by(|a, b| (&a.created_at, &a.key).cmp(&(&b.created_at, &b.key)));
    Ok(out)
}

/// The proposal `key`, with its diff against the text as it stands.
pub async fn proposal(opened: &Opened, key: &str) -> Result<ProposalDetail, ProposalError> {
    let proposal = find(opened, key).await?;
    let Ok(proposed) = Proposed::parse(&proposal.target) else {
        return Ok(ProposalDetail {
            proposal,
            current_version: None,
            diff: None,
        });
    };
    let factory = match read::factory(opened).await {
        Ok(factory) => factory,
        Err(ReadError::SpaceMissing | ReadError::SpaceNotHeld { .. }) => {
            return Ok(ProposalDetail {
                proposal,
                current_version: None,
                diff: None,
            })
        }
        Err(e) => return Err(e.into()),
    };
    let current = text::find(opened, &factory, &proposed.text()).await?;
    let before = current.as_ref().map(|t| t.markdown.as_str()).unwrap_or("");
    Ok(ProposalDetail {
        current_version: current.as_ref().map(text::Text::version),
        diff: Some(diff::unified(before, &proposal.body)),
        proposal,
    })
}

/// Sets the open proposal `key` to `declined`, with the reason `why`, on a person's device.
pub async fn decline(opened: &Opened, key: &str, why: &str) -> Result<Proposal, ProposalError> {
    let why = why.trim();
    if why.is_empty() {
        return Err(ProposalError::Validation {
            message: "a decline says why, with --why".to_owned(),
        });
    }
    let (_, space) = repository(opened)?;
    let (_, kind) = me(space).await?;
    needs_a_person(kind)?;
    set_status(opened, key, ProposalStatus::Declined, Some(why), |_, _| {
        Ok(())
    })
    .await
}

/// Sets the open proposal `key` to `withdrawn`, by the member that proposed it.
pub async fn withdraw(opened: &Opened, key: &str) -> Result<Proposal, ProposalError> {
    set_status(
        opened,
        key,
        ProposalStatus::Withdrawn,
        None,
        |proposal, me| {
            if proposal.created_by == me {
                Ok(())
            } else {
                Err(ProposalError::NotTheProposer {
                    key: proposal.key.clone(),
                })
            }
        },
    )
    .await
}

/// Whether a member of `kind` may accept or decline a proposal, or edit a rule directly: a
/// person's device only. NoCentralDB refuses an agent's write into the factory space as well; this
/// Refuses a text of `target` that holds HTML with the first line that holds it.
pub(crate) fn no_html(target: &Target, markdown: &str) -> Result<(), ProposalError> {
    match text::html_line_of(target, markdown) {
        Some(line) => Err(ProposalError::HasHtml {
            target: target.to_string(),
            line,
        }),
        None => Ok(()),
    }
}

/// refuses it first, with a clear code (RFC 0013, "Who may do what with `nxs`").
pub fn needs_a_person(kind: MemberKind) -> Result<(), ProposalError> {
    match kind {
        MemberKind::Device => Ok(()),
        kind => Err(ProposalError::NeedsAPerson { kind }),
    }
}

/// Sets the open proposal `key` to `status`, with `comment`, once `allowed` passes for it and this
/// member.
pub(crate) async fn set_status(
    opened: &Opened,
    key: &str,
    status: ProposalStatus,
    comment: Option<&str>,
    allowed: impl FnOnce(&Proposal, &str) -> Result<(), ProposalError>,
) -> Result<Proposal, ProposalError> {
    let (space_id, space) = repository(opened)?;
    let (me, _) = me(space).await?;
    let me = me.to_string();
    let (object, proposal) = find_object(opened, &space_id, key).await?;
    if proposal.status != ProposalStatus::Open {
        return Err(ProposalError::NotOpen {
            key: proposal.key,
            status: proposal.status,
        });
    }
    allowed(&proposal, &me)?;
    let now = time::now_micros();
    let id = object.id();
    opened
        .write(&space_id, |w| {
            let mut values = vec![
                ("status", Value::from(status.as_str())),
                ("statusAt", Value::from(now.as_str())),
                ("statusBy", Value::from(me.as_str())),
            ];
            if let Some(comment) = comment {
                values.push(("statusComment", Value::from(comment)));
            }
            w.update(COLLECTION, id, values)
        })
        .await?;
    find(opened, key).await
}

/// The proposal `key` of the repository space.
pub(crate) async fn find(opened: &Opened, key: &str) -> Result<Proposal, ProposalError> {
    let (space_id, _) = repository(opened)?;
    Ok(find_object(opened, &space_id, key).await?.1)
}

/// The object of the proposal `key` in the open space `space`, the one created first should two
/// hold the key, and the proposal it holds.
pub(crate) async fn find_object(
    opened: &Opened,
    space: &SpaceId,
    key: &str,
) -> Result<(Object, Proposal), ProposalError> {
    let object = opened
        .find(space, COLLECTION, "byKey", vec![Value::from(key)])
        .await?
        .into_iter()
        .filter(|o| !o.deleted())
        .min_by_key(|o| (field(o, "createdAt"), o.id().to_string()))
        .ok_or_else(|| ProposalError::NotFound {
            key: key.to_owned(),
        })?;
    let proposal = proposal_of(opened, space, &object).await?;
    Ok((object, proposal))
}

/// The proposal `object` of the open space `space` holds, its ticket by key.
async fn proposal_of(
    opened: &Opened,
    space: &SpaceId,
    object: &Object,
) -> Result<Proposal, ProposalError> {
    let optional = |name: &str| Some(field(object, name)).filter(|v| !v.is_empty());
    let ticket = match object.get::<Reference>("ticket")? {
        Some(target) => match opened.get(space, TICKETS, target.id).await? {
            Some(ticket) => Some(field(&ticket, "key")),
            None => Some(target.id.to_string()),
        },
        None => None,
    };
    Ok(Proposal {
        key: field(object, "key"),
        target: field(object, "target"),
        base_version: optional("baseVersion"),
        body: field(object, "body"),
        why: field(object, "why"),
        ticket,
        status: ProposalStatus::parse(&field(object, "status")).unwrap_or(ProposalStatus::Open),
        status_at: optional("statusAt"),
        status_by: optional("statusBy"),
        status_comment: optional("statusComment"),
        created_at: field(object, "createdAt"),
        created_by: field(object, "createdBy"),
    })
}

/// The keys of every ticket, every goal and every proposal of the open space `space`, with their
/// creators: a proposal shares its tag's counter with the tickets (decided by pm on NXS-637), and
/// so does a goal of the repository space (RFC 0013, "Goals"; NXS-640).
pub(crate) async fn every_key(
    opened: &Opened,
    space: &SpaceId,
) -> Result<Vec<mint::Minted>, KeyError> {
    let mut keys = mint::every_ticket_key(opened, space).await?;
    keys.extend(crate::coordination_keys::goal_keys(opened, space).await?);
    for object in &opened
        .find(space, COLLECTION, "byCreatedAt", Vec::new())
        .await?
    {
        if let Some(minted) = mint::minted(object, "createdBy")? {
            keys.push(minted);
        }
    }
    Ok(keys)
}

/// The repository space of `opened`, the first open space, held.
pub(crate) fn repository(opened: &Opened) -> Result<(SpaceId, &Space), ProposalError> {
    match opened.spaces().first() {
        Some((id, Some(held))) => Ok((*id, held)),
        Some((id, None)) => Err(ProposalError::Key(KeyError::NotHeld { space: *id })),
        None => Err(ProposalError::Database {
            message: "no space is open".to_owned(),
        }),
    }
}

/// This database's member in `space`, and its kind.
pub(crate) async fn me(space: &Space) -> Result<(MemberId, MemberKind), ProposalError> {
    space
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self)
        .map(|m| (m.id, members::kind(m.kind)))
        .ok_or_else(|| ProposalError::Database {
            message: "this database's member is not a member of the repository space".to_owned(),
        })
}

/// Why a proposal was refused, or not written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProposalError {
    /// A read of the factory space refused: a target that names no part, a retirement of a role
    /// that does not exist, or a factory space this database does not hold.
    Read(ReadError),
    /// The ticket named could not be resolved, or the key not minted.
    Key(KeyError),
    /// An argument is missing or empty, such as the reason.
    Validation { message: String },
    /// The proposed text is empty.
    Empty { target: String },
    /// A role's front matter is not a valid `prime` block.
    InvalidPrime { message: String },
    /// No proposal holds the key.
    NotFound { key: String },
    /// The proposal is no longer open.
    NotOpen { key: String, status: ProposalStatus },
    /// Only the member that proposed it withdraws a proposal.
    NotTheProposer { key: String },
    /// Only a person's device accepts or declines a proposal, or edits a rule directly.
    NeedsAPerson { kind: MemberKind },
    /// The proposal and a change since its base both change these blocks of the text as it
    /// stands, each named by its first line; or the text it was written against is gone.
    Conflict { key: String, blocks: Vec<String> },
    /// An edit named the version it was written against, and the target is at another one now:
    /// `current`, `None` while the target has no text (NXS-693). Nothing was written.
    VersionMoved {
        target: String,
        base: String,
        current: Option<String>,
    },
    /// The text holds HTML, which no factory text may hold (NOC-588); `line` is the first line
    /// that holds it, counted from 1.
    HasHtml { target: String, line: usize },
    /// The role is retired: a shipped default is never written over it.
    RoleRetired { name: String },
    /// `nxs factory import` found files the rich text cannot hold, each written as
    /// `factory/<path> line <n>: <why>` or `factory/<path>: <why>`; nothing was written.
    ImportRefused { files: Vec<String> },
    /// `nxs factory import` runs in a checkout, whose base branch it reads.
    ImportNeedsACheckout,
    /// The local git holds no commit for the base `nxs factory import` was to read.
    ImportBaseMissing { base: String },
    /// The space written into holds no proposals.
    WrongSpace(WrongSpace),
    /// The database failed.
    Database { message: String },
}

impl ProposalError {
    /// The refusal's code.
    pub fn code(&self) -> &'static str {
        match self {
            ProposalError::Read(e) => e.code(),
            ProposalError::Key(e) => match e {
                KeyError::KeyNotFound { .. } => "key_not_found",
                KeyError::AmbiguousKey { .. } => "ambiguous_key",
                KeyError::NoTag { .. } => "no_tag",
                KeyError::NotSynced { .. } | KeyError::NotHeld { .. } => "not_synced",
                KeyError::Database { .. } => "io",
            },
            ProposalError::Validation { .. } => "validation",
            ProposalError::Empty { .. } => "factory_proposal_empty",
            ProposalError::InvalidPrime { .. } => "invalid_prime_block",
            ProposalError::NotFound { .. } => "factory_proposal_not_found",
            ProposalError::NotOpen { .. } => "factory_proposal_not_open",
            ProposalError::NotTheProposer { .. } => "not_the_proposer",
            ProposalError::NeedsAPerson { .. } => "factory_change_needs_a_person",
            ProposalError::Conflict { .. } => "conflict",
            ProposalError::VersionMoved { .. } => "factory_version_moved",
            ProposalError::RoleRetired { .. } => "role_retired",
            ProposalError::ImportRefused { .. } => "factory_import_refused",
            ProposalError::ImportNeedsACheckout => "factory_import_needs_a_checkout",
            ProposalError::ImportBaseMissing { .. } => "factory_import_base_missing",
            ProposalError::HasHtml { .. } => "factory_text_has_html",
            ProposalError::WrongSpace(e) => e.code().unwrap_or("validation"),
            ProposalError::Database { .. } => "io",
        }
    }
}

impl fmt::Display for ProposalError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ProposalError::Read(e) => e.fmt(f),
            ProposalError::Key(e) => e.fmt(f),
            ProposalError::Validation { message } => f.write_str(message),
            ProposalError::Empty { target } => write!(
                f,
                "the proposed text for {target} is empty; to retire a role, propose retire-role:<name>"
            ),
            ProposalError::InvalidPrime { message } => f.write_str(message),
            ProposalError::NotFound { key } => write!(f, "no proposal holds the key {key}"),
            ProposalError::NotOpen { key, status } => {
                write!(f, "the proposal {key} is {status}, and only an open one changes")
            }
            ProposalError::NotTheProposer { key } => write!(
                f,
                "only the member that proposed {key} withdraws it; a person declines it instead"
            ),
            ProposalError::NeedsAPerson { kind } => write!(
                f,
                "only a person's device changes a rule, and this member is {}",
                match kind {
                    MemberKind::Device => "a device",
                    MemberKind::Agent => "an agent",
                    MemberKind::SubAgent => "a role session",
                }
            ),
            ProposalError::VersionMoved {
                target,
                base,
                current,
            } => match current {
                Some(current) => write!(
                    f,
                    "{target} is at version {current} now, not at {base}, which the edit was \
                     written against; nothing was written: edit the text as it stands"
                ),
                None => write!(
                    f,
                    "{target} has no text yet, not version {base}, which the edit was written \
                     against; nothing was written"
                ),
            },
            ProposalError::Conflict { key, blocks } => write!(
                f,
                "the proposal {key} and a change since it was written both change {}; nothing \
                 was written: propose again against the text as it stands",
                blocks.join("; ")
            ),
            ProposalError::ImportRefused { files } => write!(
                f,
                "the rich text cannot hold {}; fix the files on the base branch and import again, \
                 nothing was written",
                files.join("; ")
            ),
            ProposalError::ImportNeedsACheckout => f.write_str(
                "nxs factory import reads factory/ from the base branch: run it in a checkout",
            ),
            ProposalError::ImportBaseMissing { base } => write!(
                f,
                "the local git holds no commit for {base}; fetch it, or name another with --base"
            ),
            ProposalError::RoleRetired { name } => write!(
                f,
                "the role {name} is retired; a shipped default is not written over it"
            ),
            ProposalError::HasHtml { target, line } => write!(
                f,
                "the text of {target} holds HTML at line {line}; a factory text holds none, so write it as plain Markdown"
            ),
            ProposalError::WrongSpace(e) => e.fmt(f),
            ProposalError::Database { message } => f.write_str(message),
        }
    }
}

impl std::error::Error for ProposalError {}

impl From<ReadError> for ProposalError {
    fn from(e: ReadError) -> Self {
        ProposalError::Read(e)
    }
}

impl From<KeyError> for ProposalError {
    fn from(e: KeyError) -> Self {
        ProposalError::Key(e)
    }
}

impl From<WriteError> for ProposalError {
    fn from(e: WriteError) -> Self {
        match e {
            WriteError::WrongSpace(e) => ProposalError::WrongSpace(e),
            e => ProposalError::Database {
                message: e.to_string(),
            },
        }
    }
}

impl From<nocentraldb::Error> for ProposalError {
    fn from(e: nocentraldb::Error) -> Self {
        ProposalError::Database {
            message: e.to_string(),
        }
    }
}
