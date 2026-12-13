//! Deleting the database and key file of a member this device created, a session's or a
//! migration member's, through NoCentralDB's delete-database call (NXS-475, NXS-478). [`delete`]
//! never discards: the SDK refuses with `invalidValue` a database that reached a relay and holds
//! changes no relay confirmed, or one that is still open in this process, and then deletes
//! nothing. [`delete_discarding`] deletes such changes too, and is only for a session's end that
//! drops the changes its relay refused, once nothing else of the member is unconfirmed (NXS-477).

use std::path::Path;
use std::time::Duration;

use nocentraldb::{DeleteDatabase, ErrorCode};

use crate::clock::{self, Instant};
use crate::sync;

/// How long a delete waits for a dropped handle of the database to close.
const CLOSING: Duration = Duration::from_secs(2);

/// Why [`delete`] deleted nothing.
#[derive(Debug)]
pub(crate) enum NotDeleted {
    /// The SDK refused: the database holds changes no relay confirmed, or it is still open.
    /// The SDK's message.
    Refused(String),
    /// The SDK failed otherwise.
    Failed(nocentraldb::Error),
}

/// Deletes the closed database at `database` and its key file `keys`, without discarding
/// unconfirmed changes. A handle that was dropped can still be closing while its sync stops
/// (NXS-431), and the SDK refuses an open database with the same code as unconfirmed changes, so
/// a refusal is retried for up to [`CLOSING`].
pub(crate) async fn delete(database: &Path, keys: &Path) -> Result<(), NotDeleted> {
    delete_with(database, keys, false).await
}

/// [`delete`], discarding the changes no relay confirmed: the SDK refuses only a database that is
/// still open. Its caller has made sure that every such change is one the relay refused, and that
/// it drops them on purpose (NXS-477).
pub(crate) async fn delete_discarding(database: &Path, keys: &Path) -> Result<(), NotDeleted> {
    delete_with(database, keys, true).await
}

async fn delete_with(database: &Path, keys: &Path, discard: bool) -> Result<(), NotDeleted> {
    let options = DeleteDatabase {
        discard_unconfirmed: discard,
        key_file: Some(keys.to_path_buf()),
    };
    let deadline = Instant::now() + CLOSING;
    loop {
        match nocentraldb::delete_database_with(database, options.clone()).await {
            Ok(()) => return Ok(()),
            Err(e) if e.code() == ErrorCode::InvalidValue && Instant::now() < deadline => {
                clock::sleep(sync::POLL).await
            }
            Err(e) if e.code() == ErrorCode::InvalidValue => {
                return Err(NotDeleted::Refused(e.to_string()))
            }
            Err(e) => return Err(NotDeleted::Failed(e)),
        }
    }
}
