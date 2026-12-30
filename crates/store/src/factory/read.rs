//! Reading a repository's rules (RFC 0013, "Commands and the seam"): every part with its version
//! and its last change ([`parts`]), one part as it stands or at an earlier version ([`part`]), and
//! a part's history newest first ([`history`]). Each read takes the factory space from the open
//! repository space's `spaceFactory` record, from the local copy only, so an engine without a
//! checkout reads as `nxs` does.
//!
//! A part's version is computed from its text as it stands. The history is the chain of the
//! part's `factoryChange` records: a change whose `previous` is not the version of the change
//! before it is a gap, and a text that is no longer the newest change's version was edited without
//! a record. An earlier version is rebuilt by applying the diffs backwards from the text as it
//! stands; a diff that does not fit, or an unrecorded edit on the way, refuses the rebuild as a
//! broken history instead of guessing.

use std::collections::BTreeMap;
use std::fmt;

use nocentraldb::{Object, Reference, Space, Value};

use super::copy;
use super::diff;
use super::guard::{CHANGE, PARTS};
use super::prime::{self, Source};
use super::record;
use super::text::{self, field, Target};
use super::version;
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::tickets::keys::TICKETS;

/// The collection of proposals, in a repository or coordination space.
const PROPOSAL: &str = "factoryProposal";

/// A part as [`parts`] lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    /// The part, as a proposal's `target` writes it.
    pub target: String,
    /// Its version, computed from its text as it stands.
    pub version: String,
    /// When its newest change was recorded; `None` when it has none.
    pub changed_at: Option<String>,
    /// The member id that recorded its newest change; `None` when it has none.
    pub changed_by: Option<String>,
    /// The key of the proposal open for it in the repository space, the oldest if several are;
    /// `None` when none is.
    pub open: Option<String>,
    /// For a role, whether it is retired; always `false` for a text.
    pub retired: bool,
    /// Why its newest change was made; `None` when it has none.
    pub changed_why: Option<String>,
    /// The source of its newest change, `person`, `shipped-default` or `import`; `None` when it
    /// has none.
    pub changed_source: Option<String>,
    /// The keys of every proposal open for it, oldest first.
    pub proposals: Vec<String>,
}

/// A part's text as [`part`] shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shown {
    pub target: String,
    pub version: String,
    /// Where the text was read from: the factory space, or for a role session, pm's copy in its
    /// ad-hoc space.
    pub source: Source,
    /// The text as Markdown; a role's with its `prime` block as front matter.
    pub markdown: String,
    /// Whether this is the text as it stands, not an earlier version.
    pub current: bool,
}

/// A part's history as [`history`] reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct History {
    pub target: String,
    /// The version of the text as it stands.
    pub version: String,
    /// Whether the text as it stands is not the newest change's version: an edit no change
    /// records, made after it.
    pub unrecorded: bool,
    /// The part's changes, newest first.
    pub changes: Vec<Change>,
}

/// One `factoryChange` of a part.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The version before it; `None` for the first text.
    pub previous: Option<String>,
    pub version: String,
    /// The unified diff from `previous` to `version`.
    pub diff: String,
    pub why: String,
    /// `person`, `shipped-default` or `import`.
    pub source: String,
    pub by: String,
    pub at: String,
    /// The proposal the change accepted; `None` for a direct change.
    pub proposal: Option<String>,
    /// The ticket the change serves; `None` when it names none.
    pub ticket: Option<String>,
    /// Whether `previous` is not the version of the change before it.
    pub gap: bool,
}

/// Every part of the repository's factory space that holds a text: `factory`, `config`, GENESIS,
/// the other parts in the model's order, then the roles that are not retired, by name.
pub async fn parts(opened: &Opened) -> Result<Vec<Part>, ReadError> {
    Ok(parts_with_retired(opened)
        .await?
        .into_iter()
        .filter(|p| !p.retired)
        .collect())
}

/// [`parts`] with the retired roles among the roles, as the browser package lists them (RFC 0013,
/// "The browser package").
pub async fn parts_with_retired(opened: &Opened) -> Result<Vec<Part>, ReadError> {
    let space = factory(opened).await?;
    let mut targets: Vec<Target> = Vec::new();
    for part in PARTS {
        targets.push(Target::Part(part));
        if *part == "config" {
            targets.push(Target::Genesis);
        }
    }
    let roles = text::every_role(opened, &space).await?;
    targets.extend(roles.iter().map(|(name, _)| Target::Role(name.clone())));
    let mut open = open_proposals(opened).await?;
    let mut out = Vec::new();
    for target in targets {
        let Some(text) = text::find_retired_too(opened, &space, &target).await? else {
            continue;
        };
        let newest = changes(opened, &space, &target).await?.pop();
        let retired = match &target {
            Target::Role(name) => roles.iter().any(|(n, retired)| n == name && *retired),
            _ => false,
        };
        let proposals = open.remove(&target.to_string()).unwrap_or_default();
        out.push(Part {
            target: target.to_string(),
            version: text.version(),
            changed_at: newest.as_ref().map(|c| field(c, "at")),
            changed_by: newest.as_ref().map(|c| field(c, "by")),
            open: proposals.first().cloned(),
            retired,
            changed_why: newest.as_ref().map(|c| field(c, "why")),
            changed_source: newest.as_ref().map(|c| field(c, "source")),
            proposals,
        });
    }
    Ok(out)
}

/// The text of `target` as it stands, or at the version `at`, rebuilt from its history.
pub async fn part(opened: &Opened, target: &str, at: Option<&str>) -> Result<Shown, ReadError> {
    let target = parse(target)?;
    // A role session reads the copies pm writes into its ad-hoc space, as `nxs prime` does (RFC
    // 0013, "How a role session reads its rules"). A copy holds no history: an earlier version is
    // read from the factory space only.
    if let Some(space) = prime::with_copies(opened).await? {
        let name = target.to_string();
        let copy = copy::newest(opened.db(), &space, &name)
            .await?
            .ok_or_else(|| ReadError::CopyMissing {
                target: name.clone(),
            })?;
        if let Some(at) = at.filter(|at| **at != copy.version) {
            return Err(ReadError::VersionMissing {
                target: name,
                version: at.to_owned(),
            });
        }
        return Ok(Shown {
            target: name,
            version: copy.version,
            source: Source::AdHocCopy,
            markdown: copy.body,
            current: true,
        });
    }
    in_space(opened, &target, at).await
}

/// The text of `target` in the factory space as it stands, or at the version `at`, rebuilt from
/// its history, whoever reads it: [`part`] for a reader without copies, and the check of the
/// copies (`copies::check`).
pub(crate) async fn in_space(
    opened: &Opened,
    target: &Target,
    at: Option<&str>,
) -> Result<Shown, ReadError> {
    let target = target.clone();
    let space = factory(opened).await?;
    let text = current(opened, &space, &target).await?;
    let version = text.version();
    let Some(at) = at.filter(|at| **at != version) else {
        return Ok(Shown {
            target: target.to_string(),
            version,
            source: Source::FactorySpace,
            markdown: text.markdown,
            current: true,
        });
    };
    let changes = changes(opened, &space, &target).await?;
    if !changes
        .iter()
        .any(|c| field(c, "version") == at || field(c, "previous") == at)
    {
        return Err(ReadError::VersionMissing {
            target: target.to_string(),
            version: at.to_owned(),
        });
    }
    let broken = |version: &str| ReadError::HistoryBroken {
        target: target.to_string(),
        version: version.to_owned(),
    };
    let mut markdown = text.markdown;
    let mut standing = version;
    for change in changes.iter().rev() {
        // Whether the text is the one the change recorded, not the one before it: the version
        // asked for, of a change that recorded a text the space holds in another form.
        let recorded = if field(change, "version") == standing {
            markdown =
                diff::revert(&markdown, &field(change, "diff")).map_err(|_| broken(&standing))?;
            false
        } else {
            let (text, before) =
                unrendered(&target, &markdown, change).ok_or_else(|| broken(&standing))?;
            let recorded = field(change, "version") == at;
            markdown = if recorded { text } else { before };
            recorded
        };
        standing = version::of_text(&markdown);
        let previous = field(change, "previous");
        if !recorded && standing != previous && !previous.is_empty() {
            return Err(broken(&standing));
        }
        if standing == at {
            return Ok(Shown {
                target: target.to_string(),
                version: standing,
                source: Source::FactorySpace,
                markdown,
                current: false,
            });
        }
    }
    Err(broken(&standing))
}

/// For a change whose version is not the text that stands after it: the text it recorded and the
/// text before it, when the change recorded a text the space holds in another form. 0.703.0-beta.1
/// and beta.2 recorded the version of the text as the person's file had it, a table with its
/// padding, while the space holds it as it renders it (NXS-674). The text recorded is the one
/// standing with the change's lines put back where its diff says; it counts only when its version
/// is the one the change recorded and it renders as the text standing, and the caller checks the
/// text before against the change's `previous`.
fn unrendered(target: &Target, standing: &str, change: &Object) -> Option<(String, String)> {
    let (recorded, before) = diff::restore(standing, &field(change, "diff")).ok()?;
    let fits = version::of_text(&recorded) == field(change, "version")
        && version::of_text(&text::rendered(target, &recorded)) == version::of_text(standing);
    fits.then_some((recorded, before))
}

/// The changes of `target`, newest first, with their gaps, and whether the text as it stands was
/// edited after the newest of them.
pub async fn history(opened: &Opened, target: &str) -> Result<History, ReadError> {
    let target = parse(target)?;
    let space = factory(opened).await?;
    let version = current(opened, &space, &target).await?.version();
    let mut before: Option<String> = None;
    let mut out = Vec::new();
    for object in changes(opened, &space, &target).await? {
        let previous = Some(field(&object, "previous")).filter(|p| !p.is_empty());
        let change = Change {
            gap: previous != before,
            previous,
            version: field(&object, "version"),
            diff: field(&object, "diff"),
            why: field(&object, "why"),
            source: field(&object, "source"),
            by: field(&object, "by"),
            at: field(&object, "at"),
            proposal: key_of(opened, &object, "proposal", PROPOSAL).await?,
            ticket: key_of(opened, &object, "ticket", TICKETS).await?,
        };
        before = Some(change.version.clone());
        out.push(change);
    }
    let unrecorded = before.is_some_and(|newest| newest != version);
    out.reverse();
    Ok(History {
        target: target.to_string(),
        version,
        unrecorded,
        changes: out,
    })
}

/// The key of the oldest open proposal of the repository space for each target, ties broken by
/// the smaller key.
async fn open_proposals(opened: &Opened) -> Result<BTreeMap<String, Vec<String>>, ReadError> {
    let Some((space, _)) = opened.spaces().first() else {
        return Ok(BTreeMap::new());
    };
    let mut open: Vec<(String, String, String)> = opened
        .find(space, PROPOSAL, "byStatus", vec![Value::from("open")])
        .await?
        .iter()
        .filter(|o| !o.deleted())
        .map(|o| (field(o, "createdAt"), field(o, "key"), field(o, "target")))
        .collect();
    open.sort();
    let mut out: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (_, key, target) in open {
        out.entry(target).or_default().push(key);
    }
    Ok(out)
}

/// The key of the object the reference `name` of `object` names in the repository space, of
/// `collection`; its object id when the repository space does not hold it, and `None` when the
/// field holds no reference.
async fn key_of(
    opened: &Opened,
    object: &Object,
    name: &str,
    collection: &str,
) -> Result<Option<String>, ReadError> {
    let Some(target) = object.get::<Reference>(name)? else {
        return Ok(None);
    };
    let found = match opened.spaces().first() {
        Some((space, _)) => opened.get(space, collection, target.id).await?,
        None => None,
    };
    Ok(Some(match found {
        Some(found) => field(&found, "key"),
        None => target.id.to_string(),
    }))
}

/// `target` as a proposal's `target` writes it, or the refusal.
fn parse(target: &str) -> Result<Target, ReadError> {
    Target::parse(target).ok_or_else(|| ReadError::TargetInvalid {
        target: target.to_owned(),
    })
}

/// The text of `target`, or the refusal for a part that has none.
async fn current(opened: &Opened, space: &Space, target: &Target) -> Result<text::Text, ReadError> {
    text::find_retired_too(opened, space, target)
        .await?
        .ok_or_else(|| ReadError::PartMissing {
            target: target.to_string(),
        })
}

/// The held factory space of the open repository space.
pub(crate) async fn factory(opened: &Opened) -> Result<Space, ReadError> {
    let id = record::read(opened).await?.ok_or(ReadError::SpaceMissing)?;
    opened
        .copy(&id)
        .await?
        .ok_or(ReadError::SpaceNotHeld { space: id })
}

/// The `factoryChange` records of `target`, oldest first: by `at`, ties broken by the smaller
/// object id.
async fn changes(
    opened: &Opened,
    space: &Space,
    target: &Target,
) -> Result<Vec<Object>, nocentraldb::Error> {
    let mut objects: Vec<Object> = opened
        .find_in(
            space,
            CHANGE,
            "byTarget",
            vec![Value::from(target.to_string())],
        )
        .await?
        .into_iter()
        .filter(|o| !o.deleted())
        .collect();
    objects.sort_by_key(|o| (field(o, "at"), o.id().to_string()));
    Ok(objects)
}

/// Why a read of the rules was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadError {
    /// The repository space names no factory space.
    SpaceMissing,
    /// The database does not hold the factory space: this member is no member of it, such as a
    /// role session, which reads its copies (RFC 0013, "How a role session reads its rules").
    SpaceNotHeld { space: SpaceId },
    /// The text is no target a proposal names.
    TargetInvalid { target: String },
    /// The factory space holds no text for the part.
    PartMissing { target: String },
    /// A role session's ad-hoc space holds copies of the rules, but none of the part.
    CopyMissing { target: String },
    /// The checkout's `factory/` folder holds these files with a text other than the factory
    /// space's, so a refresh of the copies would switch the sessions to other rules.
    FilesDiffer { files: Vec<String> },
    /// No change of the part is at or from the version.
    VersionMissing { target: String, version: String },
    /// The history does not lead back from the text as it stands: an edit no change records, or a
    /// diff that does not fit, at the version named.
    HistoryBroken { target: String, version: String },
    /// Reading the database failed.
    Database { message: String },
}

impl ReadError {
    /// The refusal's code.
    pub fn code(&self) -> &'static str {
        match self {
            ReadError::SpaceMissing => "factory_space_missing",
            ReadError::SpaceNotHeld { .. } => "factory_space_not_held",
            ReadError::TargetInvalid { .. } => "factory_target_invalid",
            ReadError::PartMissing { .. } => "factory_part_missing",
            ReadError::CopyMissing { .. } => "factory_copy_missing",
            ReadError::FilesDiffer { .. } => "factory_files_differ",
            ReadError::VersionMissing { .. } => "factory_version_missing",
            ReadError::HistoryBroken { .. } => "factory_history_broken",
            ReadError::Database { .. } => "io",
        }
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ReadError::SpaceMissing => f.write_str(
                "the repository space names no factory space yet: an admin device of the account \
                 creates it on its next `nxs sync`",
            ),
            ReadError::SpaceNotHeld { space } => write!(
                f,
                "this database does not hold the factory space {space}: only its members read it"
            ),
            ReadError::TargetInvalid { target } => write!(
                f,
                "{target} names no part: give one of {}, genesis or role:<name>",
                PARTS.join(", ")
            ),
            ReadError::PartMissing { target } => {
                write!(f, "the factory space holds no text for {target}")
            }
            ReadError::FilesDiffer { files } => write!(
                f,
                "the checkout's factory/ folder differs from the factory space in {}: a session \
                 that gets a copy stops reading these files, so run nxs factory import first, or \
                 copy the space's texts all the same with --ignore-files",
                files.join(", ")
            ),
            ReadError::CopyMissing { target } => write!(
                f,
                "the ad-hoc space holds no copy of {target}: pm writes it with `nxs factory copies --refresh`"
            ),
            ReadError::VersionMissing { target, version } => {
                write!(f, "no change of {target} is at or from version {version}")
            }
            ReadError::HistoryBroken { target, version } => write!(
                f,
                "the history of {target} does not lead back past version {version}: a change is \
                 missing or does not fit there"
            ),
            ReadError::Database { message } => f.write_str(message),
        }
    }
}

impl std::error::Error for ReadError {}

impl From<nocentraldb::Error> for ReadError {
    fn from(e: nocentraldb::Error) -> Self {
        ReadError::Database {
            message: e.to_string(),
        }
    }
}
