//! The migration member of a run (RFC 0008, "The migration member"). [`create`] makes the member
//! every change of one run is to be signed by, on the device that runs the move:
//!
//! 1. It creates the member's keys and database in `<data dir>/migration/<run>/`, as a session's
//!    folder holds them (`db/` and `member.keys`).
//! 2. The device pairs it into its own account as an agent, both ends of the pairing in this
//!    process (NoCentralDB RFC 0010, "Adding a device or an agent to an account").
//! 3. The device adds it to the repository space as writer, with a `spaceMember` record of role
//!    `migration` and a free ticket tag (`crate::members::add`; RFC 0001, "Roles in a space").
//!
//! [`remove`] ends it: the device removes it from the repository space and deletes its folder,
//! its database through NoCentralDB, which keeps a database whose changes no relay confirmed.
//! Its changes stay valid (NoCentralDB RFC 0008, "The cutoff"), and its tag is free again.
//!
//! The device checks that it is an admin of the repository space before it creates anything, so a
//! refusal leaves no folder and no member behind; a failure after the folder is created deletes
//! it again. A member added on the device holds the space only once it has synced it through a
//! relay, so [`open`] opens its database on the run's own relay (`crate::migration::run`), and the
//! run writes through it.

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use nocentraldb::{Db, OpenOptions, PairKind};

use crate::data_dir::DataDir;
#[cfg(not(target_arch = "wasm32"))]
use crate::device::RelayUrl;
use crate::member_delete::{self, NotDeleted};
use crate::members::{self, MemberError};
use crate::model;
use crate::open::InitError;
use crate::opened::Opened;

/// The file in a migration member's folder that names the v1 workspace of its run (NXS-389).
const WORKSPACE_FILE: &str = "workspace";

/// The role of the migration member's `spaceMember` record (RFC 0008, "The migration member").
pub const ROLE: &str = "migration";

/// The migration member of one run, as the device created and added it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationMember {
    /// The run, the name of the member's folder under `<data dir>/migration/`.
    pub run: String,
    /// The member's id, as 64 lowercase hex digits.
    pub member: String,
    /// Its ticket tag in the repository space.
    pub tag: String,
}

/// Why the migration member could not be created or removed.
#[derive(Debug)]
pub enum MigrationMemberError {
    /// Pairing, adding or removing it failed, such as on a device that is not an admin of the
    /// repository space.
    Member(MemberError),
    /// Its folder could not be created or deleted, or its database could not be opened.
    Open(InitError),
    /// NoCentralDB's delete-database call refused to delete its database: it holds changes no
    /// relay confirmed, or it is still open. Its database and keys are kept; `message` is the
    /// SDK's (NXS-478).
    NotDeleted { message: String },
}

impl fmt::Display for MigrationMemberError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MigrationMemberError::Member(e) => e.fmt(f),
            MigrationMemberError::Open(e) => e.fmt(f),
            MigrationMemberError::NotDeleted { message } => write!(
                f,
                "the migration member's database and keys are kept: NoCentralDB refused to delete them, since they hold unconfirmed changes or the database is still open: {message}"
            ),
        }
    }
}

impl std::error::Error for MigrationMemberError {}

impl From<MemberError> for MigrationMemberError {
    fn from(e: MemberError) -> Self {
        MigrationMemberError::Member(e)
    }
}

impl From<InitError> for MigrationMemberError {
    fn from(e: InitError) -> Self {
        MigrationMemberError::Open(e)
    }
}

impl From<nocentraldb::Error> for MigrationMemberError {
    fn from(e: nocentraldb::Error) -> Self {
        MigrationMemberError::Member(e.into())
    }
}

/// Creates the migration member of `run` on the device `device` runs as, pairs it into the
/// device's account and adds it to the repository space with role `migration` and a free tag.
pub async fn create(
    device: &Opened,
    run: &str,
    workspace: &str,
) -> Result<MigrationMember, MigrationMemberError> {
    create_tagged(device, run, workspace, None).await
}

/// [`create`], with the tag `tag` when one is given: a run carried on takes the tag of the member
/// that wrote before it stopped, so its keys continue that member's numbering.
pub async fn create_tagged(
    device: &Opened,
    run: &str,
    workspace: &str,
    tag: Option<&str>,
) -> Result<MigrationMember, MigrationMemberError> {
    let space = match device.spaces().first() {
        Some((_, Some(space))) => space,
        Some((id, None)) => return Err(MemberError::NotHeld { space: *id }.into()),
        None => {
            return Err(MemberError::Database {
                message: "no repository space is open".to_owned(),
            }
            .into())
        }
    };
    members::admin(space).await?;
    let folder = folder(device.data_dir()?, run)?;
    claim(&folder)?;
    // Before the member's database exists, so that no folder holds a member without naming its
    // workspace (NXS-389).
    if let Err(error) = fs::write(folder.join(WORKSPACE_FILE), workspace) {
        let _ = fs::remove_dir_all(&folder);
        return Err(InitError::DataDir {
            path: folder.join(WORKSPACE_FILE),
            error,
        }
        .into());
    }
    match pair_and_add(device, &folder, tag).await {
        Ok((member, tag)) => Ok(MigrationMember {
            run: run.to_owned(),
            member,
            tag,
        }),
        Err(e) => {
            let _ = fs::remove_dir_all(&folder);
            Err(e)
        }
    }
}

/// The ticket tag of the migration member `member`, from its `spaceMember` record, which stays
/// once the member is removed; `None` when no record of it holds one.
pub async fn tag(device: &Opened, member: &str) -> Result<Option<String>, MemberError> {
    members::tag_of(device, member).await
}

/// Removes the migration member `member` from the repository space and deletes its folder. Its
/// database and keys are deleted through NoCentralDB's delete-database call, which never
/// discards: a database that holds changes no relay confirmed, or that is still open, is kept with
/// its folder, and [`MigrationMemberError::NotDeleted`] says so (NXS-478).
pub async fn remove(device: &Opened, member: &MigrationMember) -> Result<(), MigrationMemberError> {
    let folder = folder(device.data_dir()?, &member.run)?;
    members::remove(device, &member.member).await?;
    member_delete::delete(&folder.join("db"), &folder.join("member.keys"))
        .await
        .map_err(|e| match e {
            NotDeleted::Refused(message) => MigrationMemberError::NotDeleted { message },
            NotDeleted::Failed(e) => InitError::from(e).into(),
        })?;
    fs::remove_dir_all(&folder).map_err(|error| InitError::DataDir {
        path: folder,
        error,
    })?;
    Ok(())
}

/// Discards the migration member `member` of a run that stopped: the device removes it from the
/// repository space if it is still a member, and deletes its folder, with the changes it wrote that
/// never reached the device, which no run then reads or syncs. Returns its tag, which is free
/// again. A folder whose database another process holds open is left alone.
pub async fn discard(
    device: &Opened,
    member: &str,
) -> Result<Option<String>, MigrationMemberError> {
    let listed = members::list(device).await?;
    let tag = members::tag_of(device, member).await?;
    if listed.iter().any(|m| m.member == member) {
        members::remove(device, member).await?;
    }
    let root = device.data_dir()?.root().join("migration");
    let Ok(entries) = fs::read_dir(&root) else {
        return Ok(tag);
    };
    for entry in entries.flatten() {
        let folder = entry.path();
        if folder.is_dir() && member_of(&folder).await.as_deref() == Some(member) {
            fs::remove_dir_all(&folder).map_err(|error| InitError::DataDir {
                path: folder.clone(),
                error,
            })?;
        }
    }
    Ok(tag)
}

/// Discards every migration member whose folder is under this device's `<data dir>/migration/`,
/// names the workspace `workspace`, and holds a member not in `named`, the members the runs of
/// that workspace name (NXS-389): a run killed before the device held it leaves such a member in
/// the space, a writer holding its tag. Returns their ids, in folder order. A folder of another
/// workspace is left to that workspace's runs. A folder that names no workspace, or whose database
/// cannot be opened, cannot be attributed: it is left alone, and said so on stderr. Called only
/// under the move's lock (`crate::migration::lock`), where no other run of this device is between
/// creating its member and holding its run.
pub async fn discard_orphans(
    device: &Opened,
    workspace: &str,
    named: &std::collections::BTreeSet<String>,
) -> Result<Vec<String>, MigrationMemberError> {
    let root = device.data_dir()?.root().join("migration");
    let Ok(entries) = fs::read_dir(&root) else {
        return Ok(Vec::new());
    };
    let mut folders: Vec<PathBuf> = entries
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.is_dir())
        .collect();
    folders.sort();
    let mut discarded = Vec::new();
    for folder in folders {
        match fs::read_to_string(folder.join(WORKSPACE_FILE)) {
            Ok(own) if own == workspace => {}
            Ok(_) => continue,
            Err(_) => {
                eprintln!(
                    "nxs migrate left {} alone: it names no workspace",
                    folder.display()
                );
                continue;
            }
        }
        let Some(member) = member_of(&folder).await else {
            eprintln!(
                "nxs migrate left {} alone: its database cannot be opened",
                folder.display()
            );
            continue;
        };
        if !named.contains(&member) {
            discard(device, &member).await?;
            discarded.push(member);
        }
    }
    Ok(discarded)
}

/// The member id of the migration member whose folder is `folder`, read from its database
/// without a relay; `None` when it cannot be opened, such as while another process holds it.
async fn member_of(folder: &Path) -> Option<String> {
    let options = OpenOptions::new(model::LOCK)
        .agent()
        .path(folder.join("db"))
        .key_file(folder.join("member.keys"));
    let db = Db::open(options).await.ok()?;
    Some(db.member().to_string())
}

#[cfg(not(target_arch = "wasm32"))]
/// The database of `member`, on the spaces and checkout `device` has open, syncing through
/// `relay`. It holds the repository space once it has synced it.
pub(crate) async fn open(
    device: &Opened,
    member: &MigrationMember,
    relay: &RelayUrl,
) -> Result<Opened, MigrationMemberError> {
    let folder = folder(device.data_dir()?, &member.run)?;
    let options = OpenOptions::new(model::LOCK)
        .agent()
        .path(folder.join("db"))
        .key_file(folder.join("member.keys"))
        .relay(relay.as_str());
    let db = Db::open(options).await.map_err(InitError::from)?;
    Ok(device.beside(db, Some(relay.clone())).await?)
}

/// The folder of `run`'s migration member in `data`.
fn folder(data: &DataDir, run: &str) -> Result<PathBuf, InitError> {
    data.migration(run).map_err(|e| InitError::DataDir {
        path: data.root().join("migration"),
        error: io::Error::new(io::ErrorKind::InvalidInput, e),
    })
}

/// Creates `folder`, which must not exist yet: a run has one migration member.
fn claim(folder: &Path) -> Result<(), InitError> {
    let failed = |error| InitError::DataDir {
        path: folder.to_path_buf(),
        error,
    };
    if let Some(parent) = folder.parent() {
        fs::create_dir_all(parent).map_err(failed)?;
    }
    fs::create_dir(folder).map_err(failed)
}

/// Opens the migration member's database in `folder` as an agent waiting to be paired, has the
/// device pair it and adds it, and returns its member id and tag.
async fn pair_and_add(
    device: &Opened,
    folder: &Path,
    tag: Option<&str>,
) -> Result<(String, String), MigrationMemberError> {
    let options = OpenOptions::new(model::LOCK)
        .pairing()
        .agent()
        .path(folder.join("db"))
        .key_file(folder.join("member.keys"));
    let db = Db::open(options).await.map_err(InitError::from)?;
    let paired = device
        .db()
        .account()
        .pair(PairKind::Agent, &db.invitation().await)
        .await?;
    db.account().complete_pairing(&paired.answer).await?;
    let invitation = db.invitation().await.to_string();
    drop(db);
    let added = members::add(device, &invitation, ROLE, None, tag, None).await?;
    let tag = added.tag.ok_or_else(|| MemberError::Database {
        message: "the migration member was added without a tag".to_owned(),
    })?;
    Ok((added.member, tag))
}

#[cfg(test)]
mod tests;
