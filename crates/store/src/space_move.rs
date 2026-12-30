//! The move of a space nobody else has seen into the person's account (RFC 0012, "When the device
//! already holds an account"; NXS-538). `nxs init` opens the device's database, which draws an
//! account of its own, and creates the repository space there. When the sync setup then finds the
//! person's account on another device, the space moves into that account, but only when nobody
//! else can have seen it:
//!
//! - [`own`] says whether every space of the device's own account is fresh (`own=fresh` in the
//!   connect URL) or one holds more (`own=kept`). A space is fresh when the device is its only
//!   member, no relay can have confirmed a change of it, and it holds only what `nxs init` wrote:
//!   its kind marker, the device's own `owner` record, its origin and the record of its factory
//!   space; the factory space `nxs init` created with it must be as fresh (RFC 0013), holding
//!   at most the shipped defaults init installed, each with its change of source
//!   `shipped-default`. The connect page and `nxs` both go by
//!   it, and `nxs` asks it again before it moves anything.
//! - [`holds_named`] says whether the device's database holds the space `nexus-flow.toml` names.
//!   Only such a space moves: a committed id of a space the device never held is kept (NXS-670).
//! - [`move_into_account`] runs once the device was paired beside its old account (`device-<n>/`):
//!   it creates the repository space again under the person's account, as `nxs init` does, with
//!   a factory space of its own, and
//!   writes the new id into `nexus-flow.toml` in place of the old one. NoCentralDB adds the
//!   account's other devices once the device syncs, and `crate::device_join::write_account_records`
//!   writes their records then. The old database stays on the device,
//!   untouched.

use std::collections::BTreeSet;
use std::path::Path;

use nocentraldb::{Db, Space};

use crate::config::Config;
use crate::data_dir::DataDir;
use crate::device::DeviceSettings;
use crate::factory;
use crate::id::SpaceId;
use crate::member_select::RunAs;
use crate::members;
use crate::model;
use crate::open::{open_db, open_in, DeviceKeys, InitError, Network};
use crate::opened;
use crate::origin;
use crate::repo_root::{RepoRoot, RootError};
use crate::space_kind::SpaceKind;
use crate::space_marker;

/// The page size of a read through an index, NoCentralDB's largest.
const PAGE: usize = 1000;

/// What the device's own account holds, as the connect URL's `own` says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Own {
    /// Every space of it is fresh, or the device holds no account: it may join an account the
    /// browser creates, and its spaces move there.
    Fresh,
    /// A space of it holds more, so the account the device holds stays the person's.
    Kept,
}

impl Own {
    /// The value of the connect URL's `own`.
    pub fn as_str(self) -> &'static str {
        match self {
            Own::Fresh => "fresh",
            Own::Kept => "kept",
        }
    }
}

/// A space created again under the person's account: the id it had and the id it has.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Moved {
    pub old: String,
    pub new: String,
    /// The name of the repository's root folder, by which the terminal names the space.
    pub name: String,
}

/// Whether every space of the account the device's database holds is fresh, for the repository
/// at or above `dir`. It opens the database off the network and never creates one.
pub async fn own(dir: &Path, data: &DataDir, keys: DeviceKeys) -> Result<Own, InitError> {
    #[cfg(not(target_arch = "wasm32"))]
    let _scope = crate::database_lock::Scope::start();
    if !data.device().exists() {
        return Ok(Own::Fresh);
    }
    let db = open_db(data, keys, None).await?;
    if db.account().identity().is_none() {
        return Ok(Own::Fresh);
    }
    let spaces: Vec<SpaceId> = db
        .spaces()
        .list()
        .await?
        .into_iter()
        .map(|info| SpaceId(info.id))
        .collect();
    if spaces.is_empty() {
        return Ok(Own::Fresh);
    }
    // Only the space `nexus-flow.toml` names can be created again and recorded there.
    let repository = match RepoRoot::find(dir) {
        Ok(root) => Config::read(&root)?.repository,
        Err(RootError::NotFound { .. }) => return Ok(Own::Kept),
        Err(e) => return Err(e.into()),
    };
    let Some(named) = spaces.iter().find(|s| s.0.to_string() == repository) else {
        return Ok(Own::Kept);
    };
    let held = db.spaces().get(named.0).await?;
    // `nxs init` creates the repository's factory space with it (RFC 0013).
    let expected = factory::record::with_factory(&db, &held).await?;
    let mut listed = spaces.clone();
    listed.sort();
    if listed != expected {
        return Ok(Own::Kept);
    }
    if !never_synced(data)? {
        return Ok(Own::Kept);
    }
    for id in expected {
        let space = db.spaces().get(id.0).await?;
        if !space.status().current().only_member || !only_init(&db, &space).await? {
            return Ok(Own::Kept);
        }
    }
    Ok(Own::Fresh)
}

/// Whether the account the device's database holds holds the repository space `nexus-flow.toml`
/// names, for the repository at or above `dir` (NXS-670). `false` when there is no database, no
/// account or no `nexus-flow.toml`. It opens the database off the network and never creates one.
///
/// Only a space this device holds can move into the person's account: a checkout whose committed
/// `nexus-flow.toml` names the project's space, on a device that never held it, keeps that id.
pub async fn holds_named(dir: &Path, data: &DataDir, keys: DeviceKeys) -> Result<bool, InitError> {
    if !data.device().exists() {
        return Ok(false);
    }
    let repository = match RepoRoot::find(dir) {
        Ok(root) => Config::read(&root)?.repository,
        Err(RootError::NotFound { .. }) => return Ok(false),
        Err(e) => return Err(e.into()),
    };
    let db = open_db(data, keys, None).await?;
    if db.account().identity().is_none() {
        return Ok(false);
    }
    Ok(db
        .spaces()
        .list()
        .await?
        .iter()
        .any(|info| info.id.to_string() == repository))
}

/// Whether no relay can have confirmed a change of the device's database: its settings name no
/// relay and record no finished sync. It stands in for a per-space flag NoCentralDB does not give
/// yet (NXS-577), and [`own`] also asks that the device be the space's only member. A relay that
/// took changes without a finished sync leaves no trace on the device.
fn never_synced(data: &DataDir) -> Result<bool, InitError> {
    let settings = DeviceSettings::read(data).map_err(|e| InitError::Database {
        message: e.to_string(),
    })?;
    Ok(settings.relay.is_none() && settings.synced_at.is_none())
}

/// Whether `space` holds only what `nxs init` wrote: one kind marker, the record of its one
/// member, at most one repository's origin and at most one `spaceFactory` record, and nothing in any other collection of the model that an index lists whole. The
/// collections no index lists whole hold records that hang from one that does, such as a ticket's
/// notes, work and references, a decision's subjects and topics and a status note's items, or
/// live in the coordination space, as goals and requests do.
async fn only_init(db: &Db, space: &Space) -> Result<bool, InitError> {
    // `nxs init` installs the shipped defaults into the factory space: its texts, roles and
    // changes are init's while every change is of source `shipped-default`.
    let defaults = only_defaults(db, space).await?;
    for (collection, indexes) in indexes() {
        let held = objects(db, space, &collection, &indexes).await?;
        let allowed = match collection.as_str() {
            space_marker::COLLECTION
            | members::record::COLLECTION
            | origin::COLLECTION
            | factory::record::COLLECTION => 1,
            factory::guard::CHANGE | factory::text::ROLE if defaults => usize::MAX,
            _ => 0,
        };
        if held > allowed {
            return Ok(false);
        }
    }
    if defaults {
        return Ok(true);
    }
    // A factory text is found by its part alone, one of a fixed few (RFC 0013).
    for part in factory::guard::PARTS {
        let query = db
            .index(factory::guard::TEXT, "byPart")?
            .equal([*part])
            .take(1);
        if !space.find(query).await?.items.is_empty() {
            return Ok(false);
        }
    }
    Ok(true)
}

/// Whether `space` holds at least one factory change and every one is of source
/// `shipped-default`: what `nxs init`'s install writes, and nothing a person or agent changed.
async fn only_defaults(db: &Db, space: &Space) -> Result<bool, InitError> {
    let query = db.index(factory::guard::CHANGE, "byAt")?.take(PAGE);
    let mut page = space.find(query.clone()).await?;
    let mut any = false;
    loop {
        for object in &page.items {
            if factory::text::field(object, "source") != "shipped-default" {
                return Ok(false);
            }
            any = true;
        }
        match (page.has_more, page.cursor.take()) {
            (true, Some(cursor)) => page = space.find(query.clone().after(cursor)).await?,
            _ => return Ok(any),
        }
    }
}

/// How many objects of `collection` in `space` any of its `indexes` finds.
async fn objects(
    db: &Db,
    space: &Space,
    collection: &str,
    indexes: &[String],
) -> Result<usize, InitError> {
    let mut ids = BTreeSet::new();
    for index in indexes {
        let query = db.index(collection, index)?.take(PAGE);
        let mut page = space.find(query.clone()).await?;
        ids.extend(page.items.iter().map(|o| o.id()));
        while let (true, Some(cursor)) = (page.has_more, page.cursor.take()) {
            page = space.find(query.clone().after(cursor)).await?;
            ids.extend(page.items.iter().map(|o| o.id()));
        }
    }
    Ok(ids.len())
}

/// Every collection of the model's lock, with the names of its indexes that list it whole: those
/// with no equality prefix.
fn indexes() -> Vec<(String, Vec<String>)> {
    let lock: serde_json::Value = serde_json::from_str(model::LOCK).unwrap_or_default();
    let Some(collections) = lock["collections"].as_object() else {
        return Vec::new();
    };
    collections
        .iter()
        .map(|(name, collection)| {
            let indexes = collection["indexes"]
                .as_object()
                .map(|indexes| {
                    indexes
                        .iter()
                        .filter(|(_, index)| index["equal"].as_u64() == Some(0))
                        .filter(|(_, index)| index["scope"].as_str() == Some("space"))
                        .map(|(name, _)| name.clone())
                        .collect()
                })
                .unwrap_or_default();
            (name.clone(), indexes)
        })
        .collect()
}

/// Creates the repository space of the repository at or above `dir` again, in the device's
/// database as it is now, the one paired into the person's account, in the same way `nxs init`
/// does: its kind marker, the device's `owner` record, the repository's origin and its factory
/// space. Then writes the new id into
/// `nexus-flow.toml` in place of the old one.
pub async fn move_into_account(
    dir: &Path,
    data: &DataDir,
    keys: DeviceKeys,
) -> Result<Moved, InitError> {
    let root = RepoRoot::find(dir)?;
    let old = Config::read(&root)?.repository;
    let (db, relay) = open_in(&root, data, RunAs::Device(keys), Network::Relay).await?;
    let space = space_marker::create(&db, SpaceKind::Repository).await?;
    let id = SpaceId(space.id());
    let opened = opened::created(db, relay, data, id).await?;
    let database = |e: members::MemberError| InitError::Database {
        message: e.to_string(),
    };
    members::write_owner(&opened, &id).await.map_err(database)?;
    origin::write_at_init(&opened, &id, root.path()).await?;
    crate::space::write_account(&opened, &id).await?;
    factory::space::create(&opened, &id)
        .await
        .map_err(|e| InitError::Database {
            message: e.to_string(),
        })?;
    let new = id.0.to_string();
    Config::write_repository(&root, &old, &new)?;
    let name = root
        .path()
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok(Moved { old, new, name })
}
