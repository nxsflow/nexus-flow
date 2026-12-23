//! A look at a persistent database without opening it for use (NXS-586): what a place holds,
//! nothing, an account database, or a pairing database that was paired or still waits, so that a
//! page chooses its opener before it opens. [`crate::memory::open_persistent`] creates an account
//! under a name not opened before, so a page cannot call it to find out.
//!
//! [`exists`] creates nothing and changes nothing. Where the place holds no database file, it
//! answers `None` without opening anything. Where it holds one, it opens the database with no
//! relay, reads its account's origin and closes it again: an open of an existing database draws
//! no keys and writes nothing, and with no relay nothing syncs.

use nocentraldb::{AccountOrigin, Db};

use crate::memory::Place;
use crate::open::InitError;

/// What a persistent database is, by how it came to hold its account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseKind {
    /// It created its account, or recovered it from the account's recovery code:
    /// [`crate::memory::open_persistent`] reopens it, and
    /// [`crate::memory_pairing::open_persistent`] refuses it.
    Account,
    /// It was opened for pairing, and a device of the person's account paired it.
    Paired,
    /// It was opened for pairing and holds no account yet: it waits to be paired.
    Waiting,
}

/// What `place` holds: `None` when no database was opened there, else the database's kind. It
/// creates nothing and changes nothing, also while this process holds the database open: the
/// open engine keeps reading and writing, and the look answers its kind at that moment, `Paired`
/// once a waiting engine completed its pairing. A browser without OPFS, and OPFS another tab holds, are
/// each an [`InitError::Storage`], as at an open.
pub async fn exists(place: Place<'_>) -> Result<Option<DatabaseKind>, InitError> {
    if !place.holds_database().await? {
        return Ok(None);
    }
    let db = Db::open(place.options()).await?;
    // Created and recovered are the origins of an account the database holds of its own; an
    // origin a later SDK adds is counted with them, since only a paired database was opened for
    // pairing.
    let kind = match db.account().origin() {
        Some(AccountOrigin::Paired) => DatabaseKind::Paired,
        Some(_) => DatabaseKind::Account,
        None => DatabaseKind::Waiting,
    };
    Ok(Some(kind))
}

/// What the database `name` in this browser is, [`exists`] on OPFS.
#[cfg(target_arch = "wasm32")]
pub async fn exists_browser(name: &str) -> Result<Option<DatabaseKind>, InitError> {
    exists(Place::Browser(name)).await
}

/// Deletes the closed database `name` in this browser with its keys (NXS-607; RFC 0012,
/// "manufakt.io's constraints for the page", point 3): its file on OPFS and its key records in
/// IndexedDB, through the SDK's delete. A database that holds changes no relay confirmed, or that
/// an engine of this worker still holds open, is refused and nothing is deleted; one that does not
/// exist is deleted as far as anything is left of it.
#[cfg(target_arch = "wasm32")]
pub async fn delete_browser(name: &str) -> Result<(), InitError> {
    Ok(nocentraldb::delete_browser_database(name).await?)
}
