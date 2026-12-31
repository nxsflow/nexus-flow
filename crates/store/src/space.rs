//! Creating the repository space (RFC 0001, "Creating and finding a space", "Migration"): the
//! store half of `nxs init`. A repository whose `nexus-flow.toml` already names a space keeps
//! it, and the report names it; otherwise the device member creates the space as its first admin,
//! writes its own `spaceMember` record there, with role `owner` and a free tag (RFC 0001, "The
//! role record"; RFC 0002, "Ticket ids"; NEX-240), and records the space's id in a new
//! `nexus-flow.toml` at the root. Only the creation writes that record, so `init` run again
//! writes no second one. Every space the store creates gets
//! the marker that names its kind (`crate::space_marker`): `init` a repository space, [`create`]
//! a space of the kind its caller names.
//!
//! A v1 workspace (`.nxs/`) beside it is never opened or written: the space starts empty, and
//! the report says the v1 data was not moved (RFC 0008 designs the move). A checkout without
//! `.nxs/` may still come from a repository that uses v1: the report names the files only v1
//! writes into the tree ([`v1_markers`]), so the move is run where `.nxs/` is.

use std::path::Path;

use crate::config::Config;
use crate::data_dir::DataDir;
use crate::factory;
use crate::id::SpaceId;
use crate::member_select::RunAs;
use crate::members;
use crate::open::{open_in, open_member, Network};
use crate::opened;
use crate::origin;
use crate::repo_root::{RepoRoot, RootError};
use crate::space_kind::SpaceKind;
use crate::space_marker;

pub mod v1_markers;

pub use crate::open::{
    open_error, storage_reason, DeviceKeys, InitError, StorageReason, KEYCHAIN_ADVICE,
};

/// v1's workspace folder at the repository's root.
const V1_WORKSPACE: &str = ".nxs";

/// How the device's database reaches other members.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SyncMode {
    /// No relay: the space is local to this device (RFC 0001, "Sync", **Island mode.**).
    Island,
    /// The device's settings name a relay, and the database syncs through it while it is open
    /// (RFC 0001, "Sync", **One relay per member database.**).
    Relay,
}

/// What `init` did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InitReport {
    /// The repository space's id, as `nexus-flow.toml` names it.
    pub space: String,
    /// Whether this call created the space; `false` when the file already named one.
    pub created: bool,
    /// Whether the device's database holds the space: `false` in a checkout whose
    /// `nexus-flow.toml` names a space this device never held, which `nxs sync` gets once the
    /// device is in an account that holds it (NXS-670).
    pub held: bool,
    /// How the space syncs.
    pub sync: SyncMode,
    /// Whether the root holds a v1 workspace, `.nxs/`, which was left as it was.
    pub v1_workspace: bool,
    /// The files only v1 writes into the tree that the root holds, as paths relative to it
    /// ([`v1_markers::find`]); empty in a repository that never used v1.
    pub v1_markers: Vec<String>,
    /// The identity of the device's account, 64 lowercase hex digits, by which a relay's
    /// allowlist admits it (NoCentralDB RFC 0015); `None` while the device waits to be paired.
    pub account_identity: Option<String>,
}

impl InitReport {
    /// The report's lines, for a person to read.
    pub fn lines(&self) -> Vec<String> {
        let mut lines = Vec::new();
        if self.created {
            lines.push(format!(
                "created the repository space {} and recorded it in nexus-flow.toml; commit the file",
                self.space
            ));
        } else if self.held {
            lines.push(format!(
                "nexus-flow.toml already names the repository space {}; nothing was created",
                self.space
            ));
        } else {
            lines.push(format!(
                "nexus-flow.toml names the repository space {}, which this device does not hold yet; nxs sync gets it once this device is in an account that holds it",
                self.space
            ));
        }
        match self.sync {
            SyncMode::Island => lines.push(
                "no relay is set, so the space stays on this device in island mode; nxs sync --relay <url> connects it"
                    .to_owned(),
            ),
            SyncMode::Relay => lines.push(
                "the space syncs through the relay set on this device; nxs sync waits until nothing is behind or unconfirmed"
                    .to_owned(),
            ),
        }
        if self.v1_workspace {
            lines.push(format!(
                "the v1 data in {V1_WORKSPACE}/ was not moved into the space and is left as it was"
            ));
        } else if !self.v1_markers.is_empty() {
            lines.push(format!(
                "this repository was used with v1 ({}), but its v1 workspace {V1_WORKSPACE}/ is not in this checkout; run nxs migrate where {V1_WORKSPACE}/ is",
                self.v1_markers.join(", ")
            ));
        }
        if self.created {
            lines.push(
                "this device is the space's only admin: if it is lost, nobody can add or remove members again; add a second admin device"
                    .to_owned(),
            );
        }
        lines
    }
}

/// Opens the device member's database and gives the repository at or above `dir` its space.
/// When no `nexus-flow.toml` is found from `dir` upward, `dir` becomes the root.
pub async fn init(dir: &Path, data: &DataDir, keys: DeviceKeys) -> Result<InitReport, InitError> {
    #[cfg(not(target_arch = "wasm32"))]
    let _scope = crate::database_lock::Scope::start();
    let (root, existing) = match RepoRoot::find(dir) {
        Ok(root) => {
            let config = Config::read(&root)?;
            (root, Some(config.repository))
        }
        Err(RootError::NotFound { .. }) => (RepoRoot::at(dir), None),
        Err(e) => return Err(e.into()),
    };
    let (db, relay) = open_in(&root, data, RunAs::Device(keys), Network::Relay).await?;
    let account_identity = db.account().identity();
    let sync = match relay {
        Some(_) => SyncMode::Relay,
        None => SyncMode::Island,
    };
    let (space, created, held) = match existing {
        Some(space) => {
            let held = db
                .spaces()
                .list()
                .await?
                .iter()
                .any(|info| info.id.to_string() == space);
            (space, false, held)
        }
        None => {
            let space = space_marker::create(&db, SpaceKind::Repository).await?;
            let id = SpaceId(space.id());
            let opened = opened::created(db, relay, data, id).await?;
            members::write_owner(&opened, &id)
                .await
                .map_err(|e| InitError::Database {
                    message: e.to_string(),
                })?;
            origin::write_at_init(&opened, &id, root.path()).await?;
            write_account(&opened, &id).await?;
            factory::space::create(&opened, &id)
                .await
                .map_err(|e| InitError::Database {
                    message: e.to_string(),
                })?;
            let space = space.id().to_string();
            Config::new(&space).write_new(root.path())?;
            (space, true, true)
        }
    };
    Ok(InitReport {
        space,
        created,
        held,
        sync,
        v1_workspace: root.path().join(V1_WORKSPACE).symlink_metadata().is_ok(),
        v1_markers: v1_markers::find(root.path()),
        account_identity,
    })
}

/// Writes, in the space just created, the records of the account's other devices NoCentralDB
/// added to it (its RFC 0010, "Which spaces a new device joins"; NXS-552), with the role the
/// creating device holds there.
pub(crate) async fn write_account(opened: &opened::Opened, id: &SpaceId) -> Result<(), InitError> {
    members::own::write_account_in(opened, id)
        .await
        .map(drop)
        .map_err(|e| InitError::Database {
            message: e.to_string(),
        })
}

/// Creates a space of kind `kind`, with the device member as its first admin and the marker that
/// names its kind, and returns its id: a coordination space, or the ad-hoc space pm gives a role
/// session. [`init`] creates the repository space the same way.
pub async fn create(
    data: &DataDir,
    keys: DeviceKeys,
    kind: SpaceKind,
) -> Result<SpaceId, InitError> {
    #[cfg(not(target_arch = "wasm32"))]
    let _scope = crate::database_lock::Scope::start();
    let (db, _) = open_member(data, RunAs::Device(keys), Network::Relay).await?;
    Ok(SpaceId(space_marker::create(&db, kind).await?.id()))
}
