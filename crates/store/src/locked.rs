//! A write that SQLite refused as "database is locked" is tried again (NXS-406). Two opens of one
//! database live side by side, such as `nxs request watch`, which keeps the device's database
//! open and syncing, and an `nxs request comment` in a second terminal. NoCentralDB's write
//! transactions are deferred: one that has read when the other connection commits fails at once,
//! whatever the busy timeout, and SQLite rolls it back, so nothing of the change is written. The
//! next try reads afresh and goes through once the other connection is done.
//!
//! The retry goes once NoCentralDB begins its write transactions IMMEDIATE, so that a writer
//! waits for the lock in SQLite's busy timeout instead (NXS-407).

use std::thread;
use std::time::{Duration, Instant};

use nocentraldb::{Error, ErrorCode};

/// How long a write keeps trying: the busy timeout the SDK's SQLite connection waits for a lock.
const PATIENCE: Duration = Duration::from_secs(5);

/// The first pause between two tries; each pause doubles, up to [`LONGEST_PAUSE`].
const FIRST_PAUSE: Duration = Duration::from_millis(1);

/// The longest pause between two tries.
const LONGEST_PAUSE: Duration = Duration::from_millis(50);

/// Whether `error` is SQLite's "database is locked": another connection to the same file wrote.
fn is_locked(error: &Error) -> bool {
    error.code() == ErrorCode::StorageFailed && error.to_string().ends_with("database is locked")
}

/// The pacing of a write's tries: [`Patience::again`] says whether a locked write is tried once
/// more, after a pause, until [`PATIENCE`] has passed.
pub(crate) struct Patience {
    start: Instant,
    pause: Duration,
}

impl Patience {
    pub(crate) fn new() -> Patience {
        Patience {
            start: Instant::now(),
            pause: FIRST_PAUSE,
        }
    }

    /// Whether a write that failed with `error` is tried again. When it is, the call has paused
    /// first; the SDK's write runs on the caller's thread and blocks in SQLite, so the pause
    /// blocks the thread too.
    pub(crate) fn again(&mut self, error: &Error) -> bool {
        if !is_locked(error) || self.start.elapsed() >= PATIENCE {
            return false;
        }
        thread::sleep(self.pause);
        self.pause = (self.pause * 2).min(LONGEST_PAUSE);
        true
    }
}
