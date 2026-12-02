//! A stream of changes to the whole local database (RFC 0001, "The library seam":
//! `Engine::subscribe`; requirement R3), for a view that redraws: one [`Change`] per fold, with
//! the space it touched and whether it was this member's own write or came by sync. It covers
//! every space the database holds, not only the spaces opened; a caller that shows one space
//! filters by `space`.
//!
//! It follows NoCentralDB's change event (`Db::changes`), which yields one change per collection
//! a fold touched. A change here names no collection and no object, so the changes the feed has
//! ready together, which one fold's collections always are, collapse into one per run of the
//! same space and origin: a burst of folds gives one change. Neither it nor the feed waits on the
//! network; a change that sync brings arrives once it has reached the local database.

use std::collections::VecDeque;
use std::fmt;
use std::pin::Pin;
use std::task::{Context, Poll};

use futures_core::Stream;

use crate::id::SpaceId;
use crate::opened::Opened;

/// Whether a change was this member's own write or came by sync.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Origin {
    /// This member's own write, on this device.
    Local,
    /// A write of another member, or of another device, that sync brought.
    Remote,
}

/// One fold, or a burst of them, in one space.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Change {
    /// The space the fold was in.
    pub space: SpaceId,
    /// Whether it was this member's own write or came by sync.
    pub origin: Origin,
}

/// The stream [`subscribe`] returns. Dropping it stops it.
pub struct Subscription {
    feed: Pin<Box<dyn Stream<Item = nocentraldb::Change> + Send>>,
    ready: VecDeque<Change>,
    ended: bool,
}

impl fmt::Debug for Subscription {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Subscription")
            .field("ready", &self.ready)
            .field("ended", &self.ended)
            .finish_non_exhaustive()
    }
}

/// Follows the folds of `opened`'s database, from now on.
pub fn subscribe(opened: &Opened) -> Subscription {
    Subscription {
        feed: Box::pin(opened.db().changes().subscribe()),
        ready: VecDeque::new(),
        ended: false,
    }
}

impl Subscription {
    /// The next change; `None` once the feed has ended.
    pub async fn next(&mut self) -> Option<Change> {
        std::future::poll_fn(|cx| Pin::new(&mut *self).poll_next(cx)).await
    }

    /// Queues `change`, unless the last change queued already says it.
    fn queue(&mut self, change: nocentraldb::Change) {
        let space = SpaceId(change.space);
        let origin = match change.origin {
            nocentraldb::Origin::Local => Origin::Local,
            nocentraldb::Origin::Remote => Origin::Remote,
        };
        let change = Change { space, origin };
        if self.ready.back() != Some(&change) {
            self.ready.push_back(change);
        }
    }
}

impl Stream for Subscription {
    type Item = Change;

    /// Takes every change the feed has ready before it yields, so that they coalesce.
    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<Change>> {
        while !self.ended {
            match self.feed.as_mut().poll_next(cx) {
                Poll::Ready(Some(change)) => self.queue(change),
                Poll::Ready(None) => self.ended = true,
                Poll::Pending => break,
            }
        }
        match self.ready.pop_front() {
            Some(change) => Poll::Ready(Some(change)),
            None if self.ended => Poll::Ready(None),
            None => Poll::Pending,
        }
    }
}
