//! The repository space of a session's project, found or created by the browser (NXS-607; RFC
//! 0012, "A cloud session starts a project", "The browser package's calls for the one page"). The
//! browser's database is a device of the person's account; it has no checkout, so the origin comes
//! from the session's link, which the person saw on the page.
//!
//! [`find`] compares the repository spaces the database holds by the origin's key ("When two
//! origins are the same"), with the rule of "The space, found or created": a space is the
//! account's own when every admin of it is a device of the account and the browser's role record
//! there reads `owner` or `developer`, as for the merge's candidates; one of that origin whose
//! admins include another account's member was created by that account, a teammate's. It reads
//! what the database holds: the page syncs first.
//!
//! [`create`] creates the repository space under the account, as `nxs init` does, and writes its
//! kind marker, the origin, the browser's own `owner` record and the records of the account's other
//! devices NoCentralDB added to it (NXS-552). Where the only spaces of that origin are a
//! teammate's, it creates nothing ([`CreateError::SpaceOfOtherAccount`]).

use std::fmt;

use nocentraldb::{Role, Space};

use crate::id::SpaceId;
use crate::members::{self, record};
use crate::memory_spaces;
use crate::open::InitError;
use crate::opened::Opened;
use crate::origin::{self, Origin};
use crate::space_kind::SpaceKind;
use crate::space_marker;

/// The roles whose device's space counts as the account's own project (RFC 0012, "The space,
/// found or created").
const WRITING_ROLES: [&str; 2] = ["owner", "developer"];

/// The repository spaces of one origin a database holds, each list in the order of the ids.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Found {
    /// Those the database's account created, where its role record reads `owner` or `developer`.
    pub own: Vec<SpaceId>,
    /// Those another account created, a teammate's.
    pub others: Vec<SpaceId>,
}

/// The repository spaces of `origin` that `opened`'s database holds.
pub async fn find(opened: &Opened, origin: &Origin) -> Result<Found, InitError> {
    let key = origin.key();
    let Some(account) = opened.db().account().fingerprint() else {
        return Ok(Found::default());
    };
    let mut found = Found::default();
    for listed in memory_spaces::listed(opened).await? {
        let same = listed.kind == Some(SpaceKind::Repository)
            && listed.origin.as_ref().is_some_and(|o| o.key() == key);
        if !same {
            continue;
        }
        let space = opened.db().spaces().get(listed.space.0).await?;
        let admins: Vec<_> = space
            .members()
            .list()
            .await?
            .into_iter()
            .filter(|m| m.role == Some(Role::Admin))
            .collect();
        let accounts = !admins.is_empty()
            && admins
                .iter()
                .all(|m| m.account == account || m.linked_to == Some(account));
        if !accounts {
            found.others.push(listed.space);
        } else if writes(opened, &space).await? {
            found.own.push(listed.space);
        }
    }
    Ok(found)
}

/// How much a repository space holds and when it last changed, which the page shows beside each
/// space [`find`] gives (MAN-145).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Activity {
    /// The tickets the space holds, archived ones included, deleted ones not.
    pub tickets: u64,
    /// The `updatedAt` of the space's ticket that changed last, an RFC 3339 time; `None` for a
    /// space without tickets. It reads the tickets only: a change of a decision or a note alone
    /// does not move it.
    pub last_change: Option<String>,
}

/// How many tickets the space `space` holds in `opened`'s database and when the newest of them
/// changed, read through the tickets' `byUpdatedAt`, as the merge's candidates are; nothing for a
/// space the database does not hold.
pub async fn activity(opened: &Opened, space: SpaceId) -> Result<Activity, InitError> {
    let held = opened.db().spaces().get(space.0).await?;
    let tickets: Vec<_> = opened
        .find_in(&held, "ticketsTicket", "byUpdatedAt", Vec::new())
        .await?
        .into_iter()
        .filter(|t| !t.deleted())
        .collect();
    Ok(Activity {
        tickets: tickets.len() as u64,
        last_change: tickets
            .first()
            .and_then(|t| t.get::<&str>("updatedAt").ok().flatten())
            .map(str::to_owned),
    })
}

/// Whether this database's member holds a role record in `space` that reads `owner` or
/// `developer`.
async fn writes(opened: &Opened, space: &Space) -> Result<bool, InitError> {
    let me = opened.db().member();
    let role = record::read(opened.db(), space, me)
        .await
        .map_err(database)?
        .and_then(|r| r.role);
    Ok(role.is_some_and(|r| WRITING_ROLES.contains(&r.as_str())))
}

/// Why [`create`] created nothing.
#[derive(Debug)]
pub enum CreateError {
    /// Every space of the origin the database holds was created by another account.
    SpaceOfOtherAccount,
    /// The database failed.
    Database(InitError),
}

impl fmt::Display for CreateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CreateError::SpaceOfOtherAccount => f.write_str(
                "the only space of this project was created by another account; nothing was created",
            ),
            CreateError::Database(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for CreateError {}

impl From<InitError> for CreateError {
    fn from(e: InitError) -> Self {
        CreateError::Database(e)
    }
}

impl From<nocentraldb::Error> for CreateError {
    fn from(e: nocentraldb::Error) -> Self {
        CreateError::Database(e.into())
    }
}

/// Creates the repository space of `origin` under `opened`'s account and returns its id; the
/// reads answer from it afterwards. A database that holds a space of `origin` only from another
/// account is [`CreateError::SpaceOfOtherAccount`], and nothing is created.
pub async fn create(opened: &mut Opened, origin: &Origin) -> Result<SpaceId, CreateError> {
    let found = find(opened, origin).await?;
    if found.own.is_empty() && !found.others.is_empty() {
        return Err(CreateError::SpaceOfOtherAccount);
    }
    let space = space_marker::create(opened.db(), SpaceKind::Repository).await?;
    let id = SpaceId(space.id());
    memory_spaces::read_from(opened, id).await?;
    members::write_owner(opened, &id).await.map_err(database)?;
    origin::write(&space, origin).await?;
    members::own::write_account_in(opened, &id)
        .await
        .map_err(database)?;
    Ok(id)
}

fn database(e: impl fmt::Display) -> InitError {
    InitError::Database {
        message: e.to_string(),
    }
}
