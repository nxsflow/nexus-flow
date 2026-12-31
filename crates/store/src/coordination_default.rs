//! The account's default coordination (RFC 0014, "Where the board lives"): the coordination space
//! the repositories in no group share, marked as the default by one `coordinationDefault` record
//! in it, which the device that creates it writes once.
//!
//! - [`find`] reads the coordination spaces the device's database holds and takes the one with a
//!   `coordinationDefault` record; of two, the one created first, ties broken by the smaller space
//!   id ([`earliest`]).
//! - [`ensure`] is the step a person's device is to run at `nxs sync` (NXS-652) for a repository
//!   whose space names no coordination: it finds the default, or creates it, and joins the
//!   repository to it as `nxs space join-coordination` does. The caller runs it only once the
//!   account's spaces have caught up ([`caught_up`]), so it does not create a second default it
//!   could not yet see. For pm and the role sessions it does nothing: an agent creates no space.

use nocentraldb::Value;

use crate::clock;
use crate::config::Config;
use crate::coordination::JoinError;
use crate::factory;
use crate::genesis_text::utc;
use crate::id::SpaceId;
use crate::members::{self, MemberKind};
use crate::opened::Opened;
use crate::repo_root::RepoRoot;
use crate::requests::{self, name, Coordination, CoordinationError};
use crate::space_coordination;
use crate::space_kind::SpaceKind;
use crate::space_marker::{self, Marked};

/// The collection whose record marks a coordination space as the account's default.
pub const COLLECTION: &str = "coordinationDefault";
const BY_CREATED_AT: &str = "byCreatedAt";

/// The account's default coordination among the coordination spaces the database holds, open or
/// not: the one with a `coordinationDefault` record, the earliest if there are two.
pub async fn find(opened: &Opened) -> Result<Option<SpaceId>, CoordinationError> {
    let mut defaults = Vec::new();
    for (id, space) in opened.copies().await? {
        if space_marker::read_held(opened, &space).await? != Marked::Kind(SpaceKind::Coordination) {
            continue;
        }
        let first = opened
            .find_in(&space, COLLECTION, BY_CREATED_AT, Vec::new())
            .await?
            .iter()
            .filter(|o| !o.deleted())
            .filter_map(|o| o.get::<&str>("createdAt").ok().flatten().map(str::to_owned))
            .min();
        if let Some(created) = first {
            defaults.push((id, created));
        }
    }
    Ok(earliest(&defaults))
}

/// Of the defaults `defaults`, each a space and when its record was created, the one created
/// first, ties broken by the smaller space id.
pub fn earliest(defaults: &[(SpaceId, String)]) -> Option<SpaceId> {
    defaults
        .iter()
        .min_by(|(a, at_a), (b, at_b)| {
            at_a.cmp(at_b)
                .then_with(|| a.to_string().cmp(&b.to_string()))
        })
        .map(|(id, _)| *id)
}

/// Joins the checkout's repository to the account's default coordination, which it creates when
/// the database holds none, if its `nexus-flow.toml` and its space name no coordination; returns
/// the join, or `None` when there was nothing to do. Only a person's device runs it: a session's
/// database and an agent's, pm's included, return `None`. A repository without an origin joins
/// under the name of its folder.
pub async fn ensure(opened: &mut Opened) -> Result<Option<Coordination>, CoordinationError> {
    if opened.session().is_some() || opened.device_keys().is_none() || !device(opened).await? {
        return Ok(None);
    }
    let Some(checkout) = opened.checkout() else {
        return Ok(None);
    };
    let root = RepoRoot::find(&checkout.path).map_err(JoinError::Root)?;
    if Config::read(&root)
        .map_err(JoinError::Config)?
        .coordination
        .is_some()
    {
        return Ok(None);
    }
    if space_coordination::read(opened).await?.is_some() {
        return Ok(None);
    }
    let folder = match name::from_origin(root.path()) {
        Ok(_) => None,
        Err(_) => Some(folder_name(&root)?),
    };
    find_or_create_and_join(opened, folder.as_deref())
        .await
        .map(Some)
}

/// Joins the checkout's repository to the account's default coordination, which it creates when
/// the database holds none, as `nxs space join-coordination --default` does: under `name`, else
/// the name of the git remote `origin`, else the folder's. Only a person's device may: a session's
/// or an agent's database is refused with [`CoordinationError::DefaultNeedsAPerson`]. Joining
/// again writes nothing; a `nexus-flow.toml` that names another coordination is refused, as a
/// join refuses it.
pub async fn join(
    opened: &mut Opened,
    name: Option<&str>,
) -> Result<Coordination, CoordinationError> {
    if opened.session().is_some() || opened.device_keys().is_none() || !device(opened).await? {
        return Err(CoordinationError::DefaultNeedsAPerson);
    }
    let checkout = opened.checkout().ok_or(CoordinationError::NoCheckout)?;
    let root = RepoRoot::find(&checkout.path).map_err(JoinError::Root)?;
    let name = match name {
        Some(name) => Some(name.to_owned()),
        None => match name::from_origin(root.path()) {
            Ok(_) => None,
            Err(_) => Some(folder_name(&root)?),
        },
    };
    find_or_create_and_join(opened, name.as_deref()).await
}

/// The folder's name, as a repository name.
fn folder_name(root: &RepoRoot) -> Result<String, CoordinationError> {
    let folder = root
        .path()
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or(CoordinationError::NoName)?;
    name::check(&folder)
}

/// Finds the default, or creates it, and joins the checkout's repository to it under `name`.
async fn find_or_create_and_join(
    opened: &mut Opened,
    name: Option<&str>,
) -> Result<Coordination, CoordinationError> {
    let default = match find(opened).await? {
        Some(default) => default,
        None => create(opened).await?,
    };
    requests::join(opened, default, name).await
}

/// Whether the database runs as a person's device in the spaces it holds; an agent's database does
/// not, and one that holds no space yet cannot tell.
async fn device(opened: &Opened) -> Result<bool, CoordinationError> {
    for (_, space) in opened.spaces() {
        let Some(space) = space else { continue };
        let members = space.members().list().await?;
        if let Some(me) = members.iter().find(|m| m.is_self) {
            return Ok(members::kind(me.kind) == MemberKind::Device);
        }
    }
    Ok(false)
}

/// Creates the default: a coordination space with this device as its first admin and `owner`, the
/// account's other devices' records, its factory space, and the `coordinationDefault` record.
async fn create(opened: &mut Opened) -> Result<SpaceId, CoordinationError> {
    opened.writable()?;
    let space = SpaceId(
        space_marker::create(opened.db(), SpaceKind::Coordination)
            .await?
            .id(),
    );
    opened.open_coordination(space).await?;
    members::write_owner(opened, &space)
        .await
        .map_err(database)?;
    members::own::write_account_in(opened, &space)
        .await
        .map_err(database)?;
    factory::space::create(opened, &space)
        .await
        .map_err(database)?;
    write_record(opened, &space).await?;
    Ok(space)
}

/// Writes the `coordinationDefault` record in the open space `space`, with this device's member id
/// as its author.
async fn write_record(opened: &Opened, space: &SpaceId) -> Result<(), CoordinationError> {
    let Some((_, Some(held))) = opened.spaces().iter().find(|(id, _)| id == space) else {
        return Err(CoordinationError::NotHeld { space: *space });
    };
    let me = held
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self)
        .ok_or_else(|| CoordinationError::Database {
            message: format!("this device is not a member of {space}"),
        })?
        .id
        .to_string();
    let seconds = i64::try_from(clock::since_epoch().as_secs()).unwrap_or(i64::MAX);
    let now = utc(seconds).unwrap_or_default();
    held.write(|tx| {
        tx.create(
            COLLECTION,
            [
                ("author", Value::from(me.as_str())),
                ("createdAt", Value::from(now.as_str())),
            ],
        )
        .map(drop)
    })
    .await?;
    Ok(())
}

fn database(e: impl std::fmt::Display) -> CoordinationError {
    CoordinationError::Database {
        message: e.to_string(),
    }
}

/// Whether every space of the account the database holds, open or not, is caught up: none is
/// still being joined, and each one of nexus-flow's model has completed its first sync and is not
/// behind. [`ensure`] runs only then (RFC 0014, **Who creates it.**).
pub async fn caught_up(opened: &Opened) -> Result<bool, crate::space::InitError> {
    Ok(crate::pairing_catch_up::behind(opened).await?.is_empty())
}
