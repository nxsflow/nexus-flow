//! The browser open (NXS-398): a member's database in memory, for manufakt.io's web app, where
//! the browser is the device. It has a fresh identity of its own, a member and an account whose
//! keys live in memory only and go with the database; no data directory, no settings file and no
//! checkout, so "on main" is `null` ("Derived state").
//!
//! A person adds it on their device with `nxs member add <invitation> --role app --fingerprint
//! <fingerprint>`, from what [`invitation`] gives (RFC 0001, "Members", "Adding another
//! developer's device"). It syncs through the token-gated relay its caller gives at [`open`]
//! (RFC 0001, "Sync", **A token-gated relay.**), but only once [`caught_up`] first asks it to: it
//! opens paused, so nothing reaches the relay before the caller syncs.
//!
//! [`caught_up`] waits until one space, by id, is held and caught up with the relay. It waits for
//! the membership to arrive first, so it can be called before the person added the member. It
//! does not wait for this member's own changes to be confirmed: it writes nothing into the space,
//! and its own account space is one a relay that admits only known accounts refuses, as
//! manufakt.io's relay and NoCentralDB's test relay do.

use std::fmt;
use std::path::Path;
use std::time::Duration;

use nocentraldb::{Connection, Db, OpenOptions, SpaceModel, SyncStatus};

use crate::clock::{self, Instant};
use crate::id::SpaceId;
use crate::model;
use crate::open::InitError;
use crate::opened::{self, Opened};
use crate::sync::{connection, syncing, Behind, SpaceBehind, POLL};
use crate::token_relay::TokenRelay;
use crate::unheld::{self, Unheld};

/// The invitation of the member in memory, and its account's fingerprint, which a person passes
/// to `nxs member add` together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invited {
    /// The invitation's text.
    pub invitation: String,
    /// The account's fingerprint, as `nxs member add --fingerprint` takes it.
    pub fingerprint: String,
    /// The same fingerprint as its 32 words, in order, for a person to compare with the device
    /// that scans the invitation (NXS-685).
    pub words: Vec<String>,
}

/// Why [`caught_up`] did not finish.
#[derive(Debug)]
pub enum CaughtUpError {
    /// The space could not be opened.
    Open(InitError),
    /// The member is no longer a member of the space: it was removed, or the relay refused it.
    Removed { space: SpaceId },
    /// The relay cannot be used: its URL function gave no relay token, the relay refused the
    /// connection, or the relay stopped syncing with an error, by its code; never content.
    Relay { code: String },
    /// The relay did not admit the genesis of the space `space`, which this database created
    /// (NXS-607): no admission could be had for its account, by the admission function given at
    /// the open, or the relay did not take it. `code` is NoCentralDB's, `admission_failed`,
    /// `admission_invalid` or `admission_refused`. The space's changes stay on this device until
    /// a later sync has an admission the relay takes.
    NotAdmitted { space: SpaceId, code: String },
    /// The timeout passed while the space was still not held or behind.
    TimedOut(Behind),
}

impl fmt::Display for CaughtUpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CaughtUpError::Open(e) => e.fmt(f),
            CaughtUpError::Removed { space } => {
                write!(
                    f,
                    "this member is not a member of the space {space} any more"
                )
            }
            CaughtUpError::Relay { code } => write!(f, "the relay cannot be used: {code}"),
            CaughtUpError::NotAdmitted { space, code } => write!(
                f,
                "the relay did not admit the space {space} this database created: {code}"
            ),
            CaughtUpError::TimedOut(behind) => write!(f, "sync timed out: {behind}"),
        }
    }
}

impl std::error::Error for CaughtUpError {}

impl From<InitError> for CaughtUpError {
    fn from(e: InitError) -> Self {
        CaughtUpError::Open(e)
    }
}

/// The code of a relay function that gave no relay token.
const NO_TOKEN: &str = "relay_token_failed";

/// The SDK's sync errors after which the relay cannot be used as it is: a connection the relay
/// refused, as an authorizer refuses a token, and a protocol the relay does not speak.
const RELAY_ERRORS: [&str; 2] = ["connect_refused", "unsupported_version"];

/// The codes NoCentralDB records on a genesis the relay refused once the admission function was
/// asked: it gave no admission, gave one that is none, or the relay did not take it (NOC-984).
/// The relay's own `not_allowed` is not among them: the SDK asks for an admission after it.
const NOT_ADMITTED: [&str; 3] = ["admission_failed", "admission_invalid", "admission_refused"];

/// Fails with [`CaughtUpError::NotAdmitted`] when the relay did not admit the genesis of a space
/// `opened` holds open, for the first such space in the order of their ids.
pub(crate) fn not_admitted(opened: &Opened) -> Result<(), CaughtUpError> {
    for (id, space) in opened.spaces() {
        let Some(space) = space else { continue };
        let refused = space.status().current().refused;
        if let Some(cause) = refused
            .iter()
            .find(|r| NOT_ADMITTED.contains(&r.code.as_str()))
        {
            return Err(CaughtUpError::NotAdmitted {
                space: *id,
                code: cause.code.clone(),
            });
        }
    }
    Ok(())
}

/// Fails when the relay of `opened` cannot be used as it is: its URL function gave no relay
/// token, or `sync` ended with an error after which the relay cannot be used.
pub(crate) fn relay_failed(opened: &Opened, sync: &SyncStatus) -> Result<(), CaughtUpError> {
    if opened.token().is_some_and(|t| t.lapse().is_some()) {
        return Err(CaughtUpError::Relay {
            code: NO_TOKEN.to_owned(),
        });
    }
    match sync.error.as_deref().filter(|c| RELAY_ERRORS.contains(c)) {
        Some(code) => Err(CaughtUpError::Relay {
            code: code.to_owned(),
        }),
        None => Ok(()),
    }
}

/// Opens a new database in memory, with a fresh member and account, syncing through `relay`
/// once [`caught_up`] resumes it, and open on no space.
pub async fn open(relay: TokenRelay) -> Result<Opened, InitError> {
    let options = relay.options(OpenOptions::new(model::LOCK).in_memory());
    let db = Db::open(options).await?;
    db.sync().pause().await;
    Ok(opened::in_memory(db, relay))
}

/// Where a persistent database lives (NXS-579): on OPFS under a name, in this browser, or in a
/// folder with its keys in a file there, natively, where the seam's tests open the database the
/// browser opens.
#[derive(Debug, Clone, Copy)]
pub enum Place<'a> {
    /// The database `name` on OPFS, with its keys in IndexedDB under the same name.
    #[cfg(target_arch = "wasm32")]
    Browser(&'a str),
    /// The database in the folder, at `db`, with its keys in `member.keys`.
    Folder(&'a Path),
}

impl Place<'_> {
    /// The options that open the database here.
    pub(crate) fn options(self) -> OpenOptions {
        let options = OpenOptions::new(model::LOCK);
        match self {
            #[cfg(target_arch = "wasm32")]
            Place::Browser(name) => options.browser(name),
            Place::Folder(folder) => options
                .path(folder.join("db"))
                .key_file(folder.join("member.keys")),
        }
    }

    /// Whether a database was opened here (NXS-586): whether its file exists, where NoCentralDB
    /// keeps it, `/<name>/nocentraldb.sqlite` in the SDK's pool on OPFS, or `nocentraldb.sqlite`
    /// in the database's folder. It opens no database and draws no keys. In the browser it takes
    /// the worker's pool, as an open does, and gives it back when no database of the worker is
    /// open; a browser without OPFS and a pool another tab holds are each an
    /// [`InitError::Storage`].
    pub(crate) async fn holds_database(self) -> Result<bool, InitError> {
        match self {
            #[cfg(target_arch = "wasm32")]
            Place::Browser(name) => browser_holds(name).await,
            Place::Folder(folder) => {
                folder
                    .join("db")
                    .join(DATABASE_FILE)
                    .try_exists()
                    .map_err(|e| InitError::Database {
                        message: e.to_string(),
                    })
            }
        }
    }
}

/// The file of a database in its folder, or under its name on OPFS, as NoCentralDB names it.
const DATABASE_FILE: &str = "nocentraldb.sqlite";

/// Whether the database `name` exists on this browser's OPFS, in the pool the SDK opens it in.
#[cfg(target_arch = "wasm32")]
async fn browser_holds(name: &str) -> Result<bool, InitError> {
    use crate::open::StorageReason;
    use ncdb_core::view::browser::{self, InstallError, Storage};

    // The SDK's rule for a name, checked first, so that a name an open refuses is refused here
    // too, before anything touches the storage.
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_';
    if name.is_empty() || name.len() > 64 || !name.chars().all(allowed) {
        return Err(InitError::Database {
            message: "a database name is 1 to 64 of a-z, 0-9, - and _".to_owned(),
        });
    }
    let failed = |e: InstallError| match e {
        InstallError::Opfs(_) => InitError::Storage {
            reason: StorageReason::Failed,
            message: e.to_string(),
        },
        _ => InitError::Database {
            message: e.to_string(),
        },
    };
    if browser::install().await.map_err(failed)? == Storage::Memory {
        return Err(InitError::Storage {
            reason: StorageReason::Unavailable,
            message: "this browser offers no Origin Private File System".to_owned(),
        });
    }
    let held = browser::exists(&format!("/{name}/{DATABASE_FILE}")).await;
    // The pool goes back when no database of the worker is open, as after an open that failed;
    // with one open, the worker keeps it.
    let _ = browser::release();
    held.map_err(failed)
}

/// Opens the database at `place`, the one opener that reopens a persistent database of either
/// kind (NXS-579). A database not opened before is new, with a fresh member and an account of its
/// own, whose first device it is; it creates its account space when it first pairs another
/// device. A database opened before is reopened as it is: an account database with its account,
/// its account space and its recovery code until the person confirmed it; a database
/// [`crate::memory_pairing::open_persistent`] made with the account it was paired into, or still
/// waiting to be paired, and either way it creates no account space of its own, since NoCentralDB
/// keeps beside the log that a paired database joined another device's account, and a waiting
/// one holds no account key. It syncs through `relay` once [`caught_up`] resumes it, and is open
/// on no space.
pub async fn open_persistent(place: Place<'_>, relay: TokenRelay) -> Result<Opened, InitError> {
    let db = Db::open(relay.options(place.options())).await?;
    db.sync().pause().await;
    Ok(opened::in_memory(db, relay))
}

/// Opens the database `name` in this browser (NXS-522), [`open_persistent`] on OPFS: a reload
/// opens the same member and the spaces it holds. The SDK opens it in a Dedicated Worker, in one
/// tab of the origin at a time; a browser without OPFS, storage another tab holds and files the
/// browser dropped are each an [`InitError::Storage`], and nothing falls back to memory.
#[cfg(target_arch = "wasm32")]
pub async fn open_browser(name: &str, relay: TokenRelay) -> Result<Opened, InitError> {
    open_persistent(Place::Browser(name), relay).await
}

/// The invitation of `opened`'s member and its account's fingerprint.
pub async fn invitation(opened: &Opened) -> Invited {
    let invitation = opened.db().invitation().await;
    let fingerprint = invitation.fingerprint();
    Invited {
        words: fingerprint
            .words()
            .iter()
            .map(|w| (*w).to_owned())
            .collect(),
        fingerprint: fingerprint.to_string(),
        invitation: invitation.to_string(),
    }
}

/// The spaces `opened`'s database holds that a page reads (NXS-522), in the order of their ids:
/// those of nexus-flow's model the member is a member of. The member's own account space is no
/// such space, nor is one it is still joining or was removed from.
pub async fn spaces(opened: &Opened) -> Result<Vec<SpaceId>, InitError> {
    let listed = opened.db().spaces().list().await?;
    Ok(listed
        .into_iter()
        .filter(|space| space.model == Some(SpaceModel::Ours) && space.role.is_some())
        .map(|space| SpaceId(space.id))
        .collect())
}

/// What a page reads of its database's sync (NXS-667): the relay connection, the member's own
/// changes the relay has neither confirmed nor refused, and the SDK's sync error, for the whole
/// database rather than one space. [`caught_up`] and [`crate::memory_spaces::all_caught_up`] do
/// not wait for the member's own changes, since a change the relay refuses would keep such a wait
/// from ever ending: `unconfirmed` tells a page whether they reached the relay.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncState {
    /// The relay connection, as a wait reports it: `connected`, `connecting`, `offline`,
    /// `paused` (also before the first sync), `none` or `unknown`.
    pub connection: &'static str,
    pub unconfirmed: u64,
    /// The SDK's sync error by its code; `None` when there is none.
    pub error: Option<String>,
}

/// The sync state of `opened`'s database as it is now.
pub fn sync_state(opened: &Opened) -> SyncState {
    let sync = opened.db().sync().current();
    SyncState {
        connection: connection(sync.connection),
        unconfirmed: sync.unconfirmed,
        error: sync.error,
    }
}

/// Drops `opened`'s relay connection, or the attempt in progress, and connects at once, with the
/// backoff started over (NXS-667): a page calls it when its tab becomes visible again or the
/// network returns, since a connection that died without a close goes unnoticed for a while. The
/// database stays open, and a wait that runs keeps waiting on the new connection. A database
/// that is paused, as one is before its first sync, or that has no relay, connects nothing: the
/// first sync connects.
pub async fn reconnect(opened: &Opened) {
    match opened.db().sync().current().connection {
        Connection::Paused | Connection::None => {}
        _ => unheld::reconnect(opened).await,
    }
}

/// Opens the space `space` in `opened`, by id, without syncing: what a read of a space the
/// database does not hold yet answers from.
pub async fn watch(opened: &mut Opened, space: SpaceId) -> Result<(), InitError> {
    opened.open_by_id(space).await
}

/// Opens the space `space` in `opened` and syncs until it is held and nothing of it is behind.
/// It waits for the membership to arrive first, and connects again while the connection goes on
/// without the space (NXS-598, [`crate::unheld`]). With `timeout`, a wait that outlasts it fails
/// with what is still behind.
pub async fn caught_up(
    opened: &mut Opened,
    space: SpaceId,
    timeout: Option<Duration>,
) -> Result<(), CaughtUpError> {
    opened.open_by_id(space).await?;
    opened.db().sync().resume().await;
    let deadline = timeout.map(|t| Instant::now() + t);
    let mut unheld = Unheld::default();
    loop {
        opened.refresh().await?;
        let sync = opened.db().sync().current();
        relay_failed(opened, &sync)?;
        not_admitted(opened)?;
        let status = opened
            .spaces()
            .iter()
            .find(|(id, _)| *id == space)
            .and_then(|(_, held)| held.as_ref())
            .map(|held| held.status().current());
        let behind = SpaceBehind {
            space,
            held: status.is_some(),
            initial_sync_complete: status.as_ref().is_some_and(|s| s.initial_sync_complete),
            behind: status.as_ref().map_or(0, |s| s.behind),
        };
        if behind.initial_sync_complete && status.as_ref().is_some_and(|s| s.role.is_none()) {
            return Err(CaughtUpError::Removed { space });
        }
        let connected = sync.connection == Connection::Connected;
        if connected && behind.initial_sync_complete && behind.behind == 0 {
            return Ok(());
        }
        let waiting = connected && syncing(&sync.error) && !behind.held;
        if unheld.reconnect(waiting) {
            unheld::reconnect(opened).await;
            continue;
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            return Err(CaughtUpError::TimedOut(Behind {
                connection: connection(sync.connection),
                error: sync.error,
                unconfirmed: sync.unconfirmed,
                spaces: vec![behind],
            }));
        }
        clock::sleep(POLL).await;
    }
}
