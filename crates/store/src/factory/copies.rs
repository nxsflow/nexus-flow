//! pm's copies of the rules in its sessions' ad-hoc spaces (RFC 0013, "How a role session reads
//! its rules"; NXS-639): `nxs factory copies` lists them, `--refresh` writes a new copy of every
//! text whose newest copy is not the factory space's version, and `--check` compares every copy
//! with the factory space's text at the copy's version.
//!
//! A session stops reading its `factory/` files once its space holds a copy of FACTORY
//! ([`super::prime`]). So a refresh refuses while the checkout's `factory/` folder holds a text
//! other than the space's: until the import ran, the space holds the shipped defaults, and copying
//! them would switch the sessions from the team's files to the defaults without anyone deciding
//! it. `ignore_files` copies all the same. All of a space's copies are written in one write, so a
//! session never holds a copy of FACTORY without the rest.

use std::fs;
use std::path::Path;

use nocentraldb::{MemberId, Space, Value};

use super::compare::same_rendered;
use super::copy::{self, COLLECTION};
use super::read::{self, ReadError};
use super::text::{self, Target};
use crate::id::SpaceId;
use crate::members::ad_hoc;
use crate::opened::Opened;
use crate::tickets::time;

/// The texts every session gets a copy of, besides its own role.
const SHARED: [Target; 3] = [
    Target::Part("factory"),
    Target::Part("config"),
    Target::Genesis,
];

/// What `nxs factory copies` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// Lists the newest copy of each text in each session's space.
    List,
    /// Writes a new copy of each text whose newest copy is not the factory space's version;
    /// with `ignore_files`, also while the checkout's `factory/` folder differs from the space.
    Refresh { ignore_files: bool },
    /// Compares every newest copy with the factory space's text at its version.
    Check,
}

/// The newest copy of one text in one session's space, or one a refresh wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Copied {
    /// The ad-hoc space.
    pub space: SpaceId,
    /// The role of the session the space is for.
    pub role: String,
    /// `factory`, `config`, `genesis` or `role:<name>`.
    pub target: String,
    pub version: String,
    pub copied_at: String,
}

/// A copy whose body is not the factory space's text at its version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    pub space: SpaceId,
    pub role: String,
    pub target: String,
    pub version: String,
    /// Why it differs: `body` when the text at its version is another, `version_missing` when the
    /// factory space's history does not reach its version.
    pub reason: &'static str,
}

/// What `nxs factory copies` reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// [`Mode::List`]: the newest copy of each text, by space and target.
    Listed(Vec<Copied>),
    /// [`Mode::Refresh`]: the copies written, by space and target.
    Refreshed(Vec<Copied>),
    /// [`Mode::Check`]: how many copies were compared, and those that differ.
    Checked {
        checked: usize,
        differences: Vec<Difference>,
    },
}

/// Runs `nxs factory copies` in `mode`.
pub async fn copies(opened: &Opened, mode: Mode) -> Result<Report, ReadError> {
    let sessions = ad_hoc::sessions(opened).await.map_err(database)?;
    match mode {
        Mode::List => list(opened, &sessions).await.map(Report::Listed),
        Mode::Refresh { ignore_files } => refresh(opened, &sessions, ignore_files)
            .await
            .map(Report::Refreshed),
        Mode::Check => check(opened, &sessions).await,
    }
}

/// The texts the session of `role` gets a copy of.
fn targets(role: &str) -> Vec<Target> {
    SHARED
        .iter()
        .cloned()
        .chain([Target::Role(role.to_owned())])
        .collect()
}

/// Writes the copies of the session `member` into the ad-hoc space this member added it, as
/// [`Mode::Refresh`] writes them, the checkout's `factory/` folder guarding it the same way: what
/// `nxs member add` writes once it created a role's space (RFC 0013, "How a role session reads
/// its rules"). `None` when this member added `member` no ad-hoc space, as for a role of the
/// frame. `member` is the member id as 64 hex digits.
pub async fn for_session(opened: &Opened, member: &str) -> Result<Option<Vec<Copied>>, ReadError> {
    let Ok(id) = member.parse::<MemberId>() else {
        return Ok(None);
    };
    let Some(session) = ad_hoc::session_of(opened, id).await.map_err(database)? else {
        return Ok(None);
    };
    refresh(opened, &[session], false).await.map(Some)
}

async fn list(opened: &Opened, sessions: &[(Space, String)]) -> Result<Vec<Copied>, ReadError> {
    let mut out = Vec::new();
    for (space, role) in sessions {
        for target in targets(role) {
            let name = target.to_string();
            if let Some(found) = copy::newest(opened.db(), space, &name).await? {
                out.push(Copied {
                    space: SpaceId(space.id()),
                    role: role.clone(),
                    target: name,
                    version: found.version,
                    copied_at: found.copied_at,
                });
            }
        }
    }
    Ok(out)
}

async fn refresh(
    opened: &Opened,
    sessions: &[(Space, String)],
    ignore_files: bool,
) -> Result<Vec<Copied>, ReadError> {
    opened.writable().map_err(database)?;
    let factory = read::factory(opened).await?;
    let source = factory.id().to_string();
    // The text the factory space holds for each target a session gets, read once.
    let mut texts: Vec<(Target, text::Text)> = Vec::new();
    for (_, role) in sessions {
        for target in targets(role) {
            if texts.iter().any(|(t, _)| *t == target) {
                continue;
            }
            if let Some(found) = text::find(opened, &factory, &target).await? {
                texts.push((target, found));
            }
        }
    }
    if !ignore_files {
        if let Some(root) = opened.checkout().map(|c| c.path.clone()) {
            let differ = files_differ(&root, &texts);
            if !differ.is_empty() {
                return Err(ReadError::FilesDiffer { files: differ });
            }
        }
    }
    let mut written = Vec::new();
    for (space, role) in sessions {
        let mut due = Vec::new();
        for target in targets(role) {
            let Some((_, found)) = texts.iter().find(|(t, _)| *t == target) else {
                continue;
            };
            let name = target.to_string();
            let version = found.version();
            let newest = copy::newest(opened.db(), space, &name).await?;
            if newest.map(|c| c.version) != Some(version.clone()) {
                due.push((name, version, found.markdown.clone()));
            }
        }
        if due.is_empty() {
            continue;
        }
        let at = time::now_micros();
        let rows = due.clone();
        let source = source.clone();
        let at_write = at.clone();
        opened
            .write_held(space, move |w| {
                for (target, version, body) in &rows {
                    w.create(
                        COLLECTION,
                        [
                            ("target", Value::from(target.as_str())),
                            ("source", Value::from(source.as_str())),
                            ("version", Value::from(version.as_str())),
                            ("body", Value::from(body.as_str())),
                            ("copiedAt", Value::from(at_write.as_str())),
                        ],
                    )?;
                }
                Ok(())
            })
            .await
            .map_err(database)?;
        for (target, version, _) in due {
            written.push(Copied {
                space: SpaceId(space.id()),
                role: role.clone(),
                target,
                version,
                copied_at: at.clone(),
            });
        }
    }
    Ok(written)
}

/// The files of the checkout's `factory/` folder under `root` whose text is not the factory
/// space's, for each target in `texts`, ordered bytewise; none when the checkout holds no
/// `factory/` folder. A missing file differs.
fn files_differ(root: &Path, texts: &[(Target, text::Text)]) -> Vec<String> {
    if !root.join("factory").is_dir() {
        return Vec::new();
    }
    let mut differ: Vec<String> = texts
        .iter()
        .filter_map(|(target, found)| {
            let path = format!("factory/{}", target.file());
            let file = fs::read_to_string(root.join(&path)).ok();
            match file {
                Some(file) if same_rendered(&file, &found.markdown) => None,
                _ => Some(path),
            }
        })
        .collect();
    differ.sort();
    differ
}

async fn check(opened: &Opened, sessions: &[(Space, String)]) -> Result<Report, ReadError> {
    let mut checked = 0;
    let mut differences = Vec::new();
    for (space, role) in sessions {
        for target in targets(role) {
            let name = target.to_string();
            let Some(found) = copy::newest(opened.db(), space, &name).await? else {
                continue;
            };
            checked += 1;
            let reason = match read::in_space(opened, &target, Some(&found.version)).await {
                Ok(shown) if shown.markdown == found.body => continue,
                Ok(_) => "body",
                Err(ReadError::VersionMissing { .. } | ReadError::HistoryBroken { .. }) => {
                    "version_missing"
                }
                Err(e) => return Err(e),
            };
            differences.push(Difference {
                space: SpaceId(space.id()),
                role: role.clone(),
                target: name,
                version: found.version,
                reason,
            });
        }
    }
    Ok(Report::Checked {
        checked,
        differences,
    })
}

fn database(e: impl std::fmt::Display) -> ReadError {
    ReadError::Database {
        message: e.to_string(),
    }
}
