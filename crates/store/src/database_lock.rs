//! One writer at a time on a member's database (NXS-668): commands that write the same database
//! at the same time wait for each other.
//!
//! Every process of a member opens its one database, with no owner process (RFC 0001, "Sync runs
//! while a database is open"). A handle knows only the changes it wrote or pulled since it opened,
//! so two processes that write one database side by side would each write as if the other had not.
//! The lock keeps them apart: a process that writes takes the database's lock file, `<database>.lock`
//! beside it, exclusively before it opens the database, and lets go when it closes it. The handle
//! (`crate::opened::Opened`) holds it and frees it when it is dropped or [`Opened::let_go`]; a store
//! function that opens a database without such a handle frees it when it returns (`Scope`); any
//! other open keeps it until [`stop_writing`] or the process ends. Handles of one process share the
//! lock, so a process that opens a database twice never waits for itself, and two handles of one
//! process are not kept apart.
//!
//! It is off until [`enable`] turns it on, as the `nxs` binary does; a library that embeds the store
//! decides for itself. A process that only reads says so with [`reading`] before it opens, and takes
//! no lock; while the lock is on, a handle whose process does not hold the lock refuses every write
//! with `WriteError::ReadingOpen`, so a command that writes and opened for reading fails instead of
//! writing unguarded. A handle that stays open to sync, such as `nxs sync --watch`, lets go before
//! it waits, and writes on a fresh handle under [`hold`], which it closes before it lets go again.
//!
//! [`Opened::let_go`]: crate::opened::Opened::let_go
//!
//! A process that finds the lock held says once, through the function [`enable`] was given, that it
//! waits, and waits at most the time [`enable`] names; then the open fails with
//! [`InitError::Busy`]. The lock is an flock: the operating system frees it when the process ends,
//! however it ends, so a killed process never leaves it held. Files are opened close-on-exec, so a
//! child process such as `git` holds no copy of it.
//!
//! The SDK's own housekeeping writes are not covered: opening a database and syncing can append the
//! member's own changes without a write of the caller's, and a handle that stays open to sync does
//! so without the lock.

use std::collections::BTreeMap;
use std::fs::{File, TryLockError};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Mutex;
use std::thread;
use std::time::{Duration, Instant};

use crate::open::InitError;

/// How often a waiting process tries the lock again.
const RETRY: Duration = Duration::from_millis(50);

/// What [`enable`] set.
#[derive(Clone, Copy)]
struct Settings {
    wait: Duration,
    waiting: fn(&Path),
}

static SETTINGS: Mutex<Option<Settings>> = Mutex::new(None);

fn settings() -> Option<Settings> {
    *SETTINGS.lock().unwrap_or_else(|e| e.into_inner())
}

/// Whether this process opens only for reading.
static READING: AtomicBool = AtomicBool::new(false);

/// The holds the opens of a writing process took and no handle took over ([`adopt`]), until a
/// [`Scope`] ends, [`stop_writing`] or the process ends.
static PINNED: Mutex<Vec<(u64, Held)>> = Mutex::new(Vec::new());

/// The number the next hold in [`PINNED`] gets, so that a [`Scope`] knows the holds taken in it.
static NEXT: AtomicU64 = AtomicU64::new(0);

/// The locks this process holds, by lock file, with how many holds share each.
static HELD: Mutex<BTreeMap<PathBuf, (File, usize)>> = Mutex::new(BTreeMap::new());

/// Turns the lock on for this process: an open that writes waits at most `wait` for another
/// process's lock, and calls `waiting` once, with the database's path, when it has to wait. Only
/// the last call counts.
pub fn enable(wait: Duration, waiting: fn(&Path)) {
    *SETTINGS.lock().unwrap_or_else(|e| e.into_inner()) = Some(Settings { wait, waiting });
}

/// Says that this process only reads: its opens take no lock. A handle that stays open to sync
/// says so too, and writes only under [`hold`].
pub fn reading() {
    READING.store(true, Ordering::Relaxed);
}

/// Says that this process writes no more on the handles it opened, and lets go of the locks their
/// opens took: a command that set up its database and now keeps it open to sync, as `nxs sync`
/// does before it waits. From here on it opens as [`reading`] says, and writes only under [`hold`].
pub fn stop_writing() {
    reading();
    let pinned = std::mem::take(&mut *PINNED.lock().unwrap_or_else(|e| e.into_inner()));
    drop(pinned);
}

/// Says that this process writes again: its next opens take the lock. Only tests that run several
/// cases in one process need it.
#[cfg(feature = "test-support")]
pub fn write_again() {
    READING.store(false, Ordering::Relaxed);
}

/// Whether this process opens without the lock, as [`reading`] says.
pub fn is_reading() -> bool {
    READING.load(Ordering::Relaxed)
}

/// Whether the lock is on for this process.
pub fn is_enabled() -> bool {
    settings().is_some()
}

/// A hold of the lock on one database; the lock is freed when the last hold of this process on
/// it is dropped.
#[derive(Debug)]
#[must_use = "the lock is freed when the hold is dropped"]
pub struct Held(Option<PathBuf>);

impl Drop for Held {
    fn drop(&mut self) {
        if let Some(path) = self.0.take() {
            release(&path);
        }
    }
}

/// Takes the lock on `database` for as long as the returned hold lives, whether or not this process
/// [`reading`]: how a handle that stays open writes on a fresh handle. Holds of one process on one
/// database share the lock. With the lock off it holds nothing.
pub fn hold(database: &Path) -> Result<Held, InitError> {
    let Some(settings) = settings() else {
        return Ok(Held(None));
    };
    let path = lock_file(database);
    take(&path, &settings)?;
    Ok(Held(Some(path)))
}

/// What an open of `database` does before it opens: a process that writes takes the lock, for the
/// handle the open builds to take over ([`adopt`]), or else until a [`Scope`] ends, [`stop_writing`]
/// or the process ends.
pub(crate) fn before_open(database: &Path) -> Result<(), InitError> {
    if is_reading() {
        return Ok(());
    }
    let held = hold(database)?;
    // Kept until the process ends, when the operating system frees it, or until it stops writing.
    let number = NEXT.fetch_add(1, Ordering::Relaxed);
    PINNED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push((number, held));
    Ok(())
}

/// The hold an open of `database` took in [`before_open`], handed to the handle the open builds,
/// so that the lock is freed when that handle is closed (`crate::opened::Opened`); `None` when
/// the open took none.
pub(crate) fn adopt(database: &Path) -> Option<Held> {
    let path = lock_file(database);
    let mut pinned = PINNED.lock().unwrap_or_else(|e| e.into_inner());
    let at = pinned
        .iter()
        .position(|(_, h)| h.0.as_deref() == Some(path.as_path()))?;
    Some(pinned.swap_remove(at).1)
}

/// The span of a store function that opens a database and closes it before it returns, without a
/// handle that could take the hold (`crate::opened::Opened` does): when it is dropped, the holds
/// opens took in it are let go, so that the lock is not kept while the command goes on to wait for
/// a person or the network.
pub(crate) struct Scope(u64);

impl Scope {
    /// Starts a span; the holds taken from here on are its own.
    pub(crate) fn start() -> Scope {
        Scope(NEXT.load(Ordering::Relaxed))
    }
}

impl Drop for Scope {
    fn drop(&mut self) {
        let mine: Vec<(u64, Held)> = {
            let mut pinned = PINNED.lock().unwrap_or_else(|e| e.into_inner());
            let (mine, others) = std::mem::take(&mut *pinned)
                .into_iter()
                .partition(|(number, _)| *number >= self.0);
            *pinned = others;
            mine
        };
        drop(mine);
    }
}

/// Whether this process holds the lock on `database`.
pub(crate) fn holds(database: &Path) -> bool {
    HELD.lock()
        .unwrap_or_else(|e| e.into_inner())
        .contains_key(&lock_file(database))
}

/// The lock file of `database`: `<database>.lock`, beside it.
fn lock_file(database: &Path) -> PathBuf {
    let mut name = database.file_name().unwrap_or_default().to_os_string();
    name.push(".lock");
    database.with_file_name(name)
}

/// Locks `path` exclusively, or counts one more hold where this process holds it already.
fn take(path: &Path, settings: &Settings) -> Result<(), InitError> {
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, holds)) = held.get_mut(path) {
        *holds += 1;
        return Ok(());
    }
    let io = |error| InitError::DataDir {
        path: path.to_path_buf(),
        error,
    };
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(io)?;
    }
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(io)?;
    let start = Instant::now();
    let mut said = false;
    loop {
        match file.try_lock() {
            Ok(()) => break,
            Err(TryLockError::WouldBlock) => {}
            Err(TryLockError::Error(error)) => return Err(io(error)),
        }
        if start.elapsed() >= settings.wait {
            return Err(InitError::Busy {
                path: database_of(path),
                waited: settings.wait,
            });
        }
        if !said {
            (settings.waiting)(&database_of(path));
            said = true;
        }
        thread::sleep(RETRY);
    }
    held.insert(path.to_path_buf(), (file, 1));
    Ok(())
}

/// The database whose lock file is `path`.
fn database_of(path: &Path) -> PathBuf {
    path.with_extension("")
}

/// Counts one hold of `path` less, and frees the lock with the last.
fn release(path: &Path) {
    let mut held = HELD.lock().unwrap_or_else(|e| e.into_inner());
    let last = match held.get_mut(path) {
        Some((_, holds)) => {
            *holds -= 1;
            *holds == 0
        }
        None => false,
    };
    if last {
        if let Some((file, _)) = held.remove(path) {
            let _ = file.unlock();
        }
    }
}
