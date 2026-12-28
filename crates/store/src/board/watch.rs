//! Watching the board (RFC 0014, "`nxs needs-owner watch`"): [`watch`] follows NoCentralDB's change
//! event and reads the objects each fold touched in the coordination space.
//!
//! **Snapshot.** The watch starts with one event of change `snapshot` per open entry, in the
//! board's order, shown or not, so a pm that was offline misses no entry that waits on it. A
//! snapshot event has origin local and no reply.
//!
//! **Changes.** Then one event per change, in the order the folds come: `posted` for an entry it
//! has not seen before; `reply` for a thread item of kind `reply`; `state` and `priority` for a
//! thread item of kind `state`, which every change of state or priority writes in the same fold as
//! the entry. An entry's own update, such as a refreshed snapshot, gives no event. Each event
//! names the entry as `list` gives it after the change. With `mine`, only the entries of the
//! repository the watch acts for. The watch subscribes before it reads the snapshot, so a change
//! made while it reads is not lost.

use std::collections::{HashSet, VecDeque};
use std::fmt;
use std::pin::Pin;

use futures_core::Stream;
use nocentraldb::ObjectId;

use super::read::{entry_object, entry_of, list, reply_of, REPLIES};
use super::side::Board;
use super::{BoardEntry, BoardError, BoardFilter, BoardReply, EntryState, ReplyKind};
use crate::coordination_keys::ENTRIES;
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::requests::Repository;
use crate::subscribe::Origin;

/// What a [`BoardEvent`] reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EntryChange {
    /// The entry was open when the watch started.
    Snapshot,
    /// The entry was posted.
    Posted,
    /// The entry's state changed; the reply records it.
    State,
    /// The entry's priority changed; the reply records it.
    Priority,
    /// A reply was added to the entry's thread.
    Reply,
}

impl EntryChange {
    /// The change as it is printed.
    pub fn as_str(self) -> &'static str {
        match self {
            EntryChange::Snapshot => "snapshot",
            EntryChange::Posted => "posted",
            EntryChange::State => "state",
            EntryChange::Priority => "priority",
            EntryChange::Reply => "reply",
        }
    }
}

/// One event of a watch: what changed, whether this member wrote it or sync brought it, the entry
/// as it stands now, and the thread item the change wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardEvent {
    pub change: EntryChange,
    pub origin: Origin,
    pub entry: BoardEntry,
    pub reply: Option<BoardReply>,
}

/// The stream [`watch`] returns. Dropping it stops it.
pub struct BoardWatch<'a> {
    opened: &'a Opened,
    /// The repository space whose entries alone a `mine` watch gives.
    mine: Option<Option<String>>,
    feed: Pin<Box<dyn Stream<Item = nocentraldb::Change> + Send>>,
    ready: VecDeque<BoardEvent>,
    /// The entries of the board seen so far.
    known: HashSet<ObjectId>,
}

impl fmt::Debug for BoardWatch<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("BoardWatch")
            .field("mine", &self.mine)
            .field("ready", &self.ready)
            .finish_non_exhaustive()
    }
}

/// Watches the board of the open coordination space, as the repository `own` sees it; with
/// `mine`, only `own`'s entries, and none without `own`.
pub async fn watch<'a>(
    opened: &'a Opened,
    own: Option<&Repository>,
    mine: bool,
) -> Result<BoardWatch<'a>, BoardError> {
    let feed = Box::pin(opened.db().changes().subscribe());
    let every = BoardFilter {
        all: true,
        ..BoardFilter::default()
    };
    let entries = list(opened, own, &every).await?;
    let mine = mine.then(|| own.map(|r| r.space.clone()));
    let mut known = HashSet::new();
    let mut ready = VecDeque::new();
    for entry in entries {
        if let Ok(id) = entry.id.parse() {
            known.insert(id);
        }
        if entry.state == EntryState::Open && keeps(&mine, &entry) {
            ready.push_back(BoardEvent {
                change: EntryChange::Snapshot,
                origin: Origin::Local,
                entry,
                reply: None,
            });
        }
    }
    Ok(BoardWatch {
        opened,
        mine,
        feed,
        ready,
        known,
    })
}

/// Whether a watch limited by `mine` gives events of `entry`.
fn keeps(mine: &Option<Option<String>>, entry: &BoardEntry) -> bool {
    match mine {
        None => true,
        Some(Some(space)) => &entry.repository.space == space,
        Some(None) => false,
    }
}

impl BoardWatch<'_> {
    /// The next event; `None` once the database's change event has ended.
    pub async fn next(&mut self) -> Option<Result<BoardEvent, BoardError>> {
        loop {
            if let Some(event) = self.ready.pop_front() {
                return Some(Ok(event));
            }
            let change = std::future::poll_fn(|cx| self.feed.as_mut().poll_next(cx)).await?;
            if let Err(e) = self.take(change).await {
                return Some(Err(e));
            }
        }
    }

    /// Queues the events of one collection's change in one fold.
    async fn take(&mut self, change: nocentraldb::Change) -> Result<(), BoardError> {
        let origin = match change.origin {
            nocentraldb::Origin::Local => Origin::Local,
            nocentraldb::Origin::Remote => Origin::Remote,
        };
        let board = Board::of(self.opened).await?;
        if SpaceId(change.space) != board.id {
            return Ok(());
        }
        if change.collection == ENTRIES {
            for id in change.ids {
                if self.known.insert(id) {
                    self.queue(&board, id, EntryChange::Posted, origin, None)
                        .await?;
                }
            }
        } else if change.collection == REPLIES {
            for id in change.ids {
                let Some(object) = self.opened.get(&board.id, REPLIES, id).await? else {
                    continue;
                };
                if object.deleted() {
                    continue;
                }
                let Some(entry) = object.get::<ObjectId>("entry")? else {
                    continue;
                };
                self.known.insert(entry);
                let reply = reply_of(self.opened, &board, &object).await?;
                let kind = match reply.kind {
                    ReplyKind::Reply => EntryChange::Reply,
                    ReplyKind::State if is_priority(&reply.body) => EntryChange::Priority,
                    ReplyKind::State => EntryChange::State,
                };
                self.queue(&board, entry, kind, origin, Some(reply)).await?;
            }
        }
        Ok(())
    }

    /// Queues an event for the entry `id`, when the watch gives its events.
    async fn queue(
        &mut self,
        board: &Board<'_>,
        id: ObjectId,
        change: EntryChange,
        origin: Origin,
        reply: Option<BoardReply>,
    ) -> Result<(), BoardError> {
        let object = match entry_object(self.opened, board, id).await {
            Ok(object) => object,
            Err(BoardError::EntryNotFound { .. }) => return Ok(()),
            Err(e) => return Err(e),
        };
        let entry = entry_of(self.opened, board, &object).await?;
        if keeps(&self.mine, &entry) {
            self.ready.push_back(BoardEvent {
                change,
                origin,
                entry,
                reply,
            });
        }
        Ok(())
    }
}

/// Whether the body of a `state` item records a priority, `P0` to `P4`, rather than a state.
fn is_priority(body: &str) -> bool {
    let mut chars = body.chars();
    chars.next() == Some('P') && chars.next().is_some_and(|c| c.is_ascii_digit())
}
