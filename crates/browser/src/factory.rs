//! The factory's reads (RFC 0013, "The browser package"): `factoryParts`, `factoryPart`,
//! `factoryHistory`, `factoryProposals` and `factoryProposal`, each for the repository or
//! coordination space a page opened. The seam finds its factory space through `spaceFactory`, so a
//! page never names a factory space. Each reads the local copy only and answers the RFC's
//! TypeScript shape in camel case; a member is named by its tag and role ([`Person`]), never by
//! its member id. A space whose factory space the database does not hold, a factory space itself
//! among them, answers an empty list or `null`; a part, version or proposal it does not hold
//! answers `null`. A target that names no part, and a status that is none, reject with `invalid`.
//!
//! `installState` is the part's `nxs factory install` state from the shipped hashes, as it stands:
//! `current`, `older_default`, `team` or `retired`. A role no default ships is the team's, or
//! `retired`; GENESIS, which no install writes, is `null`.
//!
//! **Install.** `factoryInstall(spaceId)` runs `nxs factory install` without `--update` for a space
//! the browser created, and answers its report: each shipped part with its state. The browser has
//! no checkout, so the merge gate's workflow is not written, and the report holds no files.
//!
//! **Writes.** `factoryAccept`, `factoryDecline` and `factoryEdit` run the same storage-crate
//! checks as `nxs factory accept`, `decline` and `edit`, from the same Rust, with the same
//! person-only rule: the browser is a person's device, so NoCentralDB's rules are the only limit.
//! They reject with `conflict` when an accept's merge collides, naming the blocks as the command
//! does; `not-open` for a proposal that is no longer open; `not-found` for a key no proposal
//! holds; `invalid` for an empty text, a text that holds HTML (naming its line), a target that
//! names no part, a prime block the parser refuses, or a missing reason; `not-allowed` where only a person may write. A refusal writes
//! nothing.

use nexus_flow_facade::install::space::PartReport;
use nexus_flow_facade::{
    Engine, Error, FactoryChange as Change, FactoryEdit, FactoryPart as Part,
    FactoryProposal as Proposal, FactoryProposalError, FactoryProposalStatus, FactoryReadError,
    KeyError, Member, SpaceId,
};
use serde::Serialize;

use crate::{failure, member, Failure, Person, Rejection};

/// A part as `factoryParts` lists it and `factoryPart` reads it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FactoryPart {
    /// As a proposal names it: `factory`, `config`, `genesis`, `role:pm`, …
    pub target: String,
    /// `text`, `genesis` or `role`.
    pub kind: &'static str,
    /// The role's name, for a role.
    pub name: Option<String>,
    /// For a role, whether it is retired; always `false` for a text.
    pub retired: bool,
    /// The version, as a change's `version`.
    pub version: String,
    /// The text as Markdown, a role's with its `prime` block as front matter; left out by
    /// `factoryParts`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub markdown: Option<String>,
    /// The newest change; `None` for a text no change names.
    pub last_change: Option<LastChange>,
    /// The keys of the open proposals for this part, oldest first.
    pub open_proposals: Vec<String>,
    /// `current`, `older_default`, `team` or `retired`; `None` for GENESIS.
    pub install_state: Option<&'static str>,
}

/// What `factoryInstall(spaceId)` answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FactoryInstall {
    /// Each shipped part, in bytewise order, with its state.
    pub parts: Vec<InstalledPart>,
}

/// One part of `factoryInstall`'s report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstalledPart {
    pub part: String,
    /// `written`, `current`, `older_default`, `team` or `retired`.
    pub state: &'static str,
}

/// The newest change of a part: when, by whom and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LastChange {
    pub at: String,
    pub by: Person,
    pub why: String,
    /// `person`, `shipped-default` or `import`.
    pub source: String,
}

/// One change of a part, as `factoryHistory` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FactoryChange {
    pub target: String,
    pub previous: Option<String>,
    pub version: String,
    /// The unified diff, as stored.
    pub diff: String,
    pub why: String,
    /// `person`, `shipped-default` or `import`.
    pub source: String,
    /// The proposal's key; `None` for a direct change.
    pub proposal: Option<String>,
    /// The ticket's key; `None` when it names none.
    pub ticket: Option<String>,
    pub by: Person,
    pub at: String,
    /// Whether `previous` is not the version of the change before it in the chain.
    pub gap: bool,
}

/// A proposal as `factoryProposals` lists it and `factoryProposal` shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FactoryProposal {
    pub key: String,
    pub target: String,
    pub base_version: Option<String>,
    /// Whether the target moved on since `baseVersion`, so accepting may conflict.
    pub stale: bool,
    pub why: String,
    pub ticket: Option<String>,
    /// `open`, `accepted`, `declined` or `withdrawn`.
    pub status: &'static str,
    pub status_at: Option<String>,
    pub status_by: Option<Person>,
    pub status_comment: Option<String>,
    pub created_at: String,
    pub created_by: Person,
    /// The proposed text; left out by `factoryProposals`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub markdown: Option<String>,
    /// The unified diff from the text as it stands; left out by `factoryProposals`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diff: Option<String>,
}

/// What `factoryParts(spaceId)` answers: every part of the space's factory space, the retired
/// roles included, `factory`, `config`, GENESIS, the other parts, then the roles by name.
pub async fn factory_parts(
    engine: &mut Engine,
    space: SpaceId,
) -> Result<Vec<FactoryPart>, Failure> {
    engine.read_space(space).await.map_err(|e| failure(&e))?;
    let Some(parts) = held(engine.factory_parts_with_retired().await)? else {
        return Ok(Vec::new());
    };
    let members = members(engine).await?;
    let states = states(engine).await?;
    Ok(parts
        .into_iter()
        .map(|p| part(p, None, &members, &states))
        .collect())
}

/// What `factoryPart(spaceId, target, at?)` answers: the part with its text as it stands, or at
/// the version `at`; `None` when the space holds no such part or no change reaches `at`.
pub async fn factory_part(
    engine: &mut Engine,
    space: SpaceId,
    target: &str,
    at: Option<&str>,
) -> Result<Option<FactoryPart>, Failure> {
    engine.read_space(space).await.map_err(|e| failure(&e))?;
    let Some(shown) = held(engine.factory_part(target, at).await)? else {
        return Ok(None);
    };
    let Some(parts) = held(engine.factory_parts_with_retired().await)? else {
        return Ok(None);
    };
    let Some(listed) = parts.into_iter().find(|p| p.target == shown.target) else {
        return Ok(None);
    };
    let members = members(engine).await?;
    let states = states(engine).await?;
    let mut out = part(listed, Some(shown.markdown), &members, &states);
    out.version = shown.version;
    Ok(Some(out))
}

/// What `factoryHistory(spaceId, target)` answers: the part's changes, newest first; empty when
/// the space holds no such part.
pub async fn factory_history(
    engine: &mut Engine,
    space: SpaceId,
    target: &str,
) -> Result<Vec<FactoryChange>, Failure> {
    engine.read_space(space).await.map_err(|e| failure(&e))?;
    let Some(history) = held(engine.factory_history(target).await)? else {
        return Ok(Vec::new());
    };
    let members = members(engine).await?;
    Ok(history
        .changes
        .into_iter()
        .map(|c| change(&history.target, c, &members))
        .collect())
}

/// What `factoryProposals(spaceId, status?)` answers: the proposals of the space, in the status
/// `status` names, newest first, each without its text and diff.
pub async fn factory_proposals(
    engine: &mut Engine,
    space: SpaceId,
    status: Option<&str>,
) -> Result<Vec<FactoryProposal>, Failure> {
    let status = match status {
        None => None,
        Some(text) => Some(FactoryProposalStatus::parse(text).ok_or_else(|| Failure {
            kind: "invalid",
            message: format!("{text} is no status: open, accepted, declined or withdrawn"),
            code: None,
        })?),
    };
    engine.read_space(space).await.map_err(|e| failure(&e))?;
    let Some(listed) = held(engine.factory_proposals(status).await)? else {
        return Ok(Vec::new());
    };
    let versions = versions(engine).await?;
    let members = members(engine).await?;
    Ok(listed
        .into_iter()
        .rev()
        .map(|p| proposal(p, &versions, &members))
        .collect())
}

/// What `factoryProposal(spaceId, key)` answers: the proposal with its text and its diff against
/// the text as it stands; `None` when the space holds no proposal `key`.
pub async fn factory_proposal(
    engine: &mut Engine,
    space: SpaceId,
    key: &str,
) -> Result<Option<FactoryProposal>, Failure> {
    engine.read_space(space).await.map_err(|e| failure(&e))?;
    let Some(detail) = held(engine.factory_proposal(key).await)? else {
        return Ok(None);
    };
    let versions = versions(engine).await?;
    let members = members(engine).await?;
    let markdown = detail.proposal.body.clone();
    let mut out = proposal(detail.proposal, &versions, &members);
    out.markdown = Some(markdown);
    out.diff = Some(detail.diff.unwrap_or_default());
    Ok(Some(out))
}

/// What `factoryAccept(spaceId, key)` answers: the proposal, accepted, once its text was merged
/// into its part with its change record.
pub async fn factory_accept(
    engine: &mut Engine,
    space: SpaceId,
    key: &str,
) -> Result<FactoryProposal, Failure> {
    engine.read_space(space).await.map_err(|e| failure(&e))?;
    let accepted = engine.factory_accept(key).await.map_err(|e| refused(&e))?;
    shown(engine, accepted).await
}

/// What `factoryDecline(spaceId, key, why)` answers: the proposal, declined with `why`.
pub async fn factory_decline(
    engine: &mut Engine,
    space: SpaceId,
    key: &str,
    why: &str,
) -> Result<FactoryProposal, Failure> {
    engine.read_space(space).await.map_err(|e| failure(&e))?;
    let declined = engine
        .factory_decline(key, why)
        .await
        .map_err(|e| refused(&e))?;
    shown(engine, declined).await
}

/// What `factoryEdit(spaceId, target, markdown, why, { baseVersion })` answers: the part with its
/// new text, after the whole new Markdown was written as anchored edits with its change record.
/// With `base`, a part at another version, or with no text, is not written: it rejects with
/// `factory-version-moved`, the code `factory_version_moved` and the `currentVersion`, `null` for
/// a part with no text (NXS-693).
pub async fn factory_edit(
    engine: &mut Engine,
    space: SpaceId,
    target: &str,
    markdown: &str,
    why: &str,
    base: Option<&str>,
) -> Result<FactoryPart, Rejection> {
    engine.read_space(space).await.map_err(|e| failure(&e))?;
    let changed = engine
        .factory_edit(FactoryEdit {
            target: target.to_owned(),
            markdown: markdown.to_owned(),
            why: why.to_owned(),
            ticket: None,
            base_version: base.map(str::to_owned),
        })
        .await
        .map_err(|e| match &e {
            Error::FactoryProposal(FactoryProposalError::VersionMoved { current, .. }) => {
                Rejection {
                    current_version: Some(Box::new(current.clone())),
                    ..Rejection::from(Failure {
                        kind: "factory-version-moved",
                        message: e.to_string(),
                        code: Some("factory_version_moved"),
                    })
                }
            }
            _ => Rejection::from(refused(&e)),
        })?;
    Ok(factory_part(engine, space, &changed.target, None)
        .await?
        .ok_or_else(|| Failure {
            kind: "other",
            message: format!("{} was written but cannot be read back", changed.target),
            code: None,
        })?)
}

/// What `factoryInstall(spaceId)` answers: each shipped part with the state the install found it
/// in, after writing the missing ones into the space's factory space. Only a person's device
/// writes there, so a refusal is `not-allowed`.
pub async fn factory_install(
    engine: &mut Engine,
    space: SpaceId,
) -> Result<FactoryInstall, Failure> {
    engine.read_space(space).await.map_err(|e| failure(&e))?;
    let report = engine
        .factory_install(None, false)
        .await
        .map_err(|e| refused(&e))?;
    Ok(FactoryInstall {
        parts: report
            .parts
            .into_iter()
            .map(|p| InstalledPart {
                part: p.part,
                state: p.state.as_str(),
            })
            .collect(),
    })
}

/// A proposal a write returned, as the reads show it.
async fn shown(engine: &Engine, written: Proposal) -> Result<FactoryProposal, Failure> {
    let versions = versions(engine).await?;
    let members = members(engine).await?;
    Ok(proposal(written, &versions, &members))
}

/// What a write rejects with for `error`.
fn refused(error: &Error) -> Failure {
    let kind = match error {
        Error::FactoryProposal(e) => match e {
            FactoryProposalError::Conflict { .. } => "conflict",
            FactoryProposalError::NotOpen { .. } => "not-open",
            FactoryProposalError::NotFound { .. } => "not-found",
            FactoryProposalError::Validation { .. }
            | FactoryProposalError::Empty { .. }
            | FactoryProposalError::InvalidPrime { .. }
            | FactoryProposalError::HasHtml { .. }
            | FactoryProposalError::Read(FactoryReadError::TargetInvalid { .. }) => "invalid",
            FactoryProposalError::NeedsAPerson { .. }
            | FactoryProposalError::NotTheProposer { .. } => "not-allowed",
            _ => return failure(error),
        },
        _ => return failure(error),
    };
    Failure {
        kind,
        message: error.to_string(),
        code: None,
    }
}

/// The answer of a read, `None` for what the database does not hold: no factory space, no such
/// part, version or proposal, or a space that holds no proposals.
fn held<T>(read: Result<T, Error>) -> Result<Option<T>, Failure> {
    let missing = match &read {
        Ok(_) => false,
        Err(Error::Factory(e)) => missing(e),
        Err(Error::FactoryProposal(e)) => match e {
            FactoryProposalError::Read(e) => missing(e),
            FactoryProposalError::NotFound { .. }
            | FactoryProposalError::WrongSpace(_)
            | FactoryProposalError::Key(KeyError::NotHeld { .. }) => true,
            _ => false,
        },
        Err(_) => false,
    };
    if missing {
        return Ok(None);
    }
    match read {
        Ok(value) => Ok(Some(value)),
        Err(Error::Factory(FactoryReadError::TargetInvalid { target })) => Err(Failure {
            kind: "invalid",
            message: format!("{target} names no part of the factory"),
            code: None,
        }),
        Err(e) => Err(failure(&e)),
    }
}

fn missing(e: &FactoryReadError) -> bool {
    matches!(
        e,
        FactoryReadError::SpaceMissing
            | FactoryReadError::SpaceNotHeld { .. }
            | FactoryReadError::PartMissing { .. }
            | FactoryReadError::VersionMissing { .. }
    )
}

/// The install state of each shipped part; empty when the database holds no factory space.
async fn states(engine: &Engine) -> Result<Vec<PartReport>, Failure> {
    Ok(held(engine.factory_install_states().await)?.unwrap_or_default())
}

async fn members(engine: &Engine) -> Result<Vec<Member>, Failure> {
    engine.members().await.map_err(|e| failure(&e))
}

/// The version of each part as it stands, by target, to tell whether a proposal is stale.
async fn versions(engine: &Engine) -> Result<Vec<(String, String)>, Failure> {
    Ok(held(engine.factory_parts_with_retired().await)?
        .unwrap_or_default()
        .into_iter()
        .map(|p| (p.target, p.version))
        .collect())
}

fn part(
    p: Part,
    markdown: Option<String>,
    members: &[Member],
    states: &[PartReport],
) -> FactoryPart {
    let (kind, name) = match p.target.strip_prefix("role:") {
        Some(name) => ("role", Some(name.to_owned())),
        None if p.target == "genesis" => ("genesis", None),
        None => ("text", None),
    };
    let last_change = match (p.changed_at, p.changed_by) {
        (Some(at), Some(by)) => Some(LastChange {
            at,
            by: member(&by, members),
            why: p.changed_why.unwrap_or_default(),
            source: p.changed_source.unwrap_or_default(),
        }),
        _ => None,
    };
    let install_state = match states.iter().find(|s| s.part == p.target) {
        Some(shipped) => Some(shipped.state.as_str()),
        None if kind == "genesis" => None,
        None if p.retired => Some("retired"),
        None => Some("team"),
    };
    FactoryPart {
        target: p.target,
        kind,
        name,
        retired: p.retired,
        version: p.version,
        markdown,
        last_change,
        open_proposals: p.proposals,
        install_state,
    }
}

fn change(target: &str, c: Change, members: &[Member]) -> FactoryChange {
    FactoryChange {
        target: target.to_owned(),
        previous: c.previous,
        version: c.version,
        diff: c.diff,
        why: c.why,
        source: c.source,
        proposal: c.proposal,
        ticket: c.ticket,
        by: member(&c.by, members),
        at: c.at,
        gap: c.gap,
    }
}

fn proposal(p: Proposal, versions: &[(String, String)], members: &[Member]) -> FactoryProposal {
    let text = match p.target.strip_prefix("retire-role:") {
        Some(name) => format!("role:{name}"),
        None => p.target.clone(),
    };
    let current = versions.iter().find(|(t, _)| *t == text).map(|(_, v)| v);
    FactoryProposal {
        stale: p.base_version.as_ref() != current,
        key: p.key,
        target: p.target,
        base_version: p.base_version,
        why: p.why,
        ticket: p.ticket,
        status: p.status.as_str(),
        status_at: p.status_at,
        status_by: p.status_by.map(|by| member(&by, members)),
        status_comment: p.status_comment,
        created_at: p.created_at,
        created_by: member(&p.created_by, members),
        markdown: None,
        diff: None,
    }
}
