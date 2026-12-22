//! A wait's reconnect for a space the connection never comes to hold (NXS-598). A member's
//! connection can stay up, with nothing unconfirmed, while the relay holds the member in a space
//! the connection was never told of, or was told of in the middle of syncing another space and
//! never synced: nothing on that connection brings the space, and a wait for it runs out its
//! timeout. A new connection does, since the relay's `welcome` names every space of the member.
//! So a wait that has seen a connected database go on without a space it waits for for
//! [`FIRST`] connects it again, through a pause and a resume, and waits twice as long before each
//! further reconnect, up to [`LONGEST`], while the space is a member's that is still being added.

use std::time::Duration;

use crate::clock::Instant;
use crate::opened::Opened;

/// How long a wait lets a connected database go without a space it waits for before it connects
/// again: a space the relay names reaches a connection in milliseconds.
const FIRST: Duration = Duration::from_secs(2);

/// The longest wait between two reconnects, for a space the member is not in yet, such as while a
/// person has still to add it.
const LONGEST: Duration = Duration::from_secs(32);

/// Since when a wait has seen a connected database without a space it waits for, and how long it
/// lets that last before it connects again.
pub(crate) struct Unheld {
    since: Option<Instant>,
    wait: Duration,
}

impl Default for Unheld {
    fn default() -> Self {
        Unheld {
            since: None,
            wait: FIRST,
        }
    }
}

impl Unheld {
    /// Records whether the wait now sees a connected database that syncs without a space it waits
    /// for; whether that has lasted long enough that the wait connects the database again.
    pub(crate) fn reconnect(&mut self, waiting: bool) -> bool {
        if !waiting {
            *self = Unheld::default();
            return false;
        }
        match self.since {
            Some(at) if at.elapsed() >= self.wait => {
                self.since = None;
                self.wait = (self.wait * 2).min(LONGEST);
                true
            }
            Some(_) => false,
            None => {
                self.since = Some(Instant::now());
                false
            }
        }
    }
}

/// Drops `opened`'s connection and connects again: the relay's `welcome` on the new connection
/// names every space of the member, and the SDK syncs each.
pub(crate) async fn reconnect(opened: &Opened) {
    let sync = opened.db().sync();
    sync.pause().await;
    sync.resume().await;
}
