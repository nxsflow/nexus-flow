//! The work a read does, counted on the thread that runs it, for the tests that bound it
//! (NXS-595): each read the store asks of the database (an object by id, or a page of an index),
//! and each `git` the derived state runs. The SDK counts neither, so the store counts them here,
//! behind the feature `test-support`; a build that ships has no counter.

use std::cell::Cell;

thread_local! {
    static READS: Cell<u64> = const { Cell::new(0) };
    static GIT: Cell<u64> = const { Cell::new(0) };
}

/// What this thread did since the last [`take`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Work {
    /// The reads the store asked of the database: one per object read by id, one per page an
    /// index gave.
    pub reads: u64,
    /// The `git` commands the store ran.
    pub git: u64,
}

/// The work this thread did since the last call, which starts the next count.
pub fn take() -> Work {
    Work {
        reads: READS.with(|c| c.replace(0)),
        git: GIT.with(|c| c.replace(0)),
    }
}

/// Counts one read asked of the database.
pub(crate) fn read() {
    READS.with(|c| c.set(c.get() + 1));
}

/// Counts one `git` run.
pub(crate) fn git() {
    GIT.with(|c| c.set(c.get() + 1));
}
