//! The store's one write path (RFC 0001, "Reading and writing"): every write of nexus-flow goes
//! through [`Opened::write`], for every member and every caller, as one change of one open space.
//! Each write a caller records is checked before NoCentralDB sees it: the collection must belong
//! in the space's kind ([`Opened::check_write`]); it must not be the marker that names the
//! space's kind (`crate::space_marker`), which only the creation of a space writes; and a set,
//! delete or restore of an existing object must not be one of a write-once collection
//! (`crate::write_once`), such as a decision. A change that writes a text into a factory space
//! must record its `factoryChange` too (`crate::factory::guard`), and the record that names a
//! space's factory space (`crate::factory::record`) is, like the origin, only the store's to write.
//! A goal moves from a repository to the coordination only (`crate::goal_move_guard`).
//! A collection only the move from v1 writes
//! (`crate::migration`) is written only through [`Opened::write_as_move`]. A refused write
//! refuses the whole change, so nothing of it is written. A change waits while another open of
//! the database writes, as NoCentralDB's write transactions take the lock before they read.

use std::fmt;

use nocentraldb::{ObjectId, Space, Transaction, Value, Written};

use crate::factory::guard::{self, ChangeMissing};
use crate::factory::record::{self, FactoryRecordWrite};
use crate::goal_move_guard::{self, OneWay};
use crate::id::SpaceId;
use crate::migration::{self, MoveOnly};
use crate::opened::Opened;
use crate::origin::{self, OriginWrite};
use crate::space_kind::{self, SpaceKind, WrongSpace};
use crate::space_marker::{self, Marked, MarkerWrite};
use crate::space_merge_guard::{self, MergeOnly};
use crate::write_once::{self, Change, WriteOnce};

/// Why a write was refused or failed. A refusal writes nothing of the change.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WriteError {
    /// The collection does not belong in the space's kind.
    WrongSpace(WrongSpace),
    /// The change would rewrite, delete or restore an existing object of a write-once
    /// collection.
    WriteOnce(WriteOnce),
    /// The collection is written only by the move from v1, and the write is not the move's.
    MoveOnly(MoveOnly),
    /// The collection is written only by the merge of a second copy, and the write is not the
    /// merge's.
    MergeOnly(MergeOnly),
    /// The collection is the marker that names the space's kind, written only when the space is
    /// created.
    Marker(MarkerWrite),
    /// The collection is the repository's origin, which only the store writes (RFC 0012).
    Origin(OriginWrite),
    /// The change writes a text into a factory space without its `factoryChange` record
    /// (RFC 0013).
    FactoryChange(ChangeMissing),
    /// The collection is the record of the space's factory space, which only the device that
    /// creates the factory space writes (RFC 0013).
    FactoryRecord(FactoryRecordWrite),
    /// The change would move a goal from the coordination to a repository (RFC 0013).
    GoalMoveIsOneWay(OneWay),
    /// The database was opened for reading, or its process stopped writing, so it takes no write
    /// outside the database's write lock (NXS-668, `crate::database_lock`): a command that writes is
    /// missing from the reading list.
    ReadingOpen,
    /// The space is not one of the open spaces.
    NotOpen(SpaceId),
    /// The space is open, but the database holds none of it yet.
    NotHeld(SpaceId),
    /// NoCentralDB refused or failed the write.
    Database(nocentraldb::Error),
}

impl fmt::Display for WriteError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WriteError::WrongSpace(e) => e.fmt(f),
            WriteError::WriteOnce(e) => e.fmt(f),
            WriteError::MoveOnly(e) => e.fmt(f),
            WriteError::MergeOnly(e) => e.fmt(f),
            WriteError::Marker(e) => e.fmt(f),
            WriteError::Origin(e) => e.fmt(f),
            WriteError::FactoryChange(e) => e.fmt(f),
            WriteError::FactoryRecord(e) => e.fmt(f),
            WriteError::GoalMoveIsOneWay(e) => e.fmt(f),
            WriteError::ReadingOpen => {
                f.write_str("a write on a database opened for reading, without its write lock")
            }
            WriteError::NotOpen(space) => write!(f, "the space {space} is not open"),
            WriteError::NotHeld(space) => write!(
                f,
                "the space {space} is not held by this database yet: sync it first"
            ),
            WriteError::Database(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for WriteError {}

impl From<WrongSpace> for WriteError {
    fn from(e: WrongSpace) -> Self {
        WriteError::WrongSpace(e)
    }
}

impl From<WriteOnce> for WriteError {
    fn from(e: WriteOnce) -> Self {
        WriteError::WriteOnce(e)
    }
}

impl From<MoveOnly> for WriteError {
    fn from(e: MoveOnly) -> Self {
        WriteError::MoveOnly(e)
    }
}

impl From<MergeOnly> for WriteError {
    fn from(e: MergeOnly) -> Self {
        WriteError::MergeOnly(e)
    }
}

impl From<MarkerWrite> for WriteError {
    fn from(e: MarkerWrite) -> Self {
        WriteError::Marker(e)
    }
}

impl From<ChangeMissing> for WriteError {
    fn from(e: ChangeMissing) -> Self {
        WriteError::FactoryChange(e)
    }
}

impl From<FactoryRecordWrite> for WriteError {
    fn from(e: FactoryRecordWrite) -> Self {
        WriteError::FactoryRecord(e)
    }
}

impl From<OneWay> for WriteError {
    fn from(e: OneWay) -> Self {
        WriteError::GoalMoveIsOneWay(e)
    }
}

impl From<OriginWrite> for WriteError {
    fn from(e: OriginWrite) -> Self {
        WriteError::Origin(e)
    }
}

impl From<nocentraldb::Error> for WriteError {
    fn from(e: nocentraldb::Error) -> Self {
        WriteError::Database(e)
    }
}

/// The writes of one change, each checked before it is recorded.
pub struct Write<'t, 'm> {
    tx: &'t mut Transaction<'m>,
    kind: Option<SpaceKind>,
    /// Whose change it is: the move's and the merge's alone write their own collections.
    by: By,
    /// What the change wrote, for the factory space's check that a text comes with its change
    /// record.
    written: guard::Written,
}

/// Whose change a write is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum By {
    /// Any caller's.
    Anyone,
    /// The move from v1's (RFC 0008).
    Move,
    /// The merge of a second copy's (RFC 0012).
    Merge,
}

impl Write<'_, '_> {
    /// Records the creation of an object of `collection` with `values`, and returns its id.
    pub fn create<'v>(
        &mut self,
        collection: &str,
        values: impl IntoIterator<Item = (&'v str, Value)>,
    ) -> Result<ObjectId, WriteError> {
        self.check(collection)?;
        let values: Vec<(&str, Value)> = values.into_iter().collect();
        goal_move_guard::check(collection, self.kind, values.iter().map(|(f, _)| *f))?;
        self.written.note(collection);
        Ok(self.tx.create(collection, values)?)
    }

    /// Records a write of `values` to the existing object `id` of `collection`, which must not be
    /// write-once.
    pub fn update<'v>(
        &mut self,
        collection: &str,
        id: ObjectId,
        values: impl IntoIterator<Item = (&'v str, Value)>,
    ) -> Result<(), WriteError> {
        self.check_change(collection, Change::Set)?;
        let values: Vec<(&str, Value)> = values.into_iter().collect();
        goal_move_guard::check(collection, self.kind, values.iter().map(|(f, _)| *f))?;
        self.written.note(collection);
        Ok(self.tx.update(collection, id, values)?)
    }

    /// Records the deletion of the existing object `id` of `collection`, which must not be
    /// write-once.
    pub fn delete(&mut self, collection: &str, id: ObjectId) -> Result<(), WriteError> {
        self.check_change(collection, Change::Delete)?;
        self.written.note(collection);
        Ok(self.tx.delete(collection, id)?)
    }

    /// Records the restore of the deleted object `id` of `collection`, which must not be
    /// write-once.
    pub fn restore(&mut self, collection: &str, id: ObjectId) -> Result<(), WriteError> {
        self.check_change(collection, Change::Restore)?;
        self.written.note(collection);
        Ok(self.tx.restore(collection, id)?)
    }

    /// Records that the existing migration record `id` is withheld: its `outcome` becomes
    /// `withheld` and its `payload`, the op's canonical bytes, is cleared. It is the one change a
    /// record takes after its create, and only the move makes it: a redaction that reaches the
    /// space as a late op withholds the text its note's record still holds (RFC 0008, "Several
    /// devices", "Redacted notes"; NXS-187).
    pub fn withhold_record(&mut self, id: ObjectId) -> Result<(), WriteError> {
        self.check(migration::RECORDS)?;
        if self.by != By::Move {
            return Err(WriteError::WriteOnce(write_once::WriteOnce {
                collection: migration::RECORDS.to_owned(),
                change: Change::Set,
            }));
        }
        Ok(self.tx.update(
            migration::RECORDS,
            id,
            [
                ("outcome", Value::from("withheld")),
                ("payload", Value::clear()),
            ],
        )?)
    }

    fn check(&self, collection: &str) -> Result<(), WriteError> {
        space_kind::check(collection, self.kind)?;
        space_marker::check(collection)?;
        origin::check(collection)?;
        record::check(collection)?;
        space_merge_guard::check(collection, self.by == By::Merge)?;
        Ok(migration::check(collection, self.by == By::Move)?)
    }

    /// The checks of a change to an existing object: its collection's kind, and that it is not
    /// write-once.
    fn check_change(&self, collection: &str, change: Change) -> Result<(), WriteError> {
        self.check(collection)?;
        Ok(write_once::check(collection, change)?)
    }
}

impl Opened {
    /// Writes what `record` records into the open space `space`, as one change. When `record`
    /// returns an error, or a write it records is refused, nothing is written and the error is
    /// returned. While another open of the database writes, the change waits for it, for up to five
    /// seconds, the SDK's busy timeout.
    pub async fn write<F>(&self, space: &SpaceId, record: F) -> Result<Written, WriteError>
    where
        F: FnOnce(&mut Write<'_, '_>) -> Result<(), WriteError>,
    {
        self.write_by(space, By::Anyone, record).await
    }

    /// [`Opened::write`], as a change of the move from v1 (RFC 0008), which alone writes a
    /// `migrationRun` or a `migrationRecord`. Only `nxs migrate` calls it; every other check
    /// holds as for any write, so a record still takes no write after its create.
    pub async fn write_as_move<F>(&self, space: &SpaceId, record: F) -> Result<Written, WriteError>
    where
        F: FnOnce(&mut Write<'_, '_>) -> Result<(), WriteError>,
    {
        self.write_by(space, By::Move, record).await
    }

    /// [`Opened::write`], as a change of the merge of a second copy of the project (RFC 0012,
    /// "When a second copy of the project merges"), which alone writes a `spaceMerge` or a
    /// `spaceMergeRecord`. Only the merge calls it; every other check holds as for any write, so a
    /// record still takes no write after its create.
    pub async fn write_as_merge<F>(&self, space: &SpaceId, record: F) -> Result<Written, WriteError>
    where
        F: FnOnce(&mut Write<'_, '_>) -> Result<(), WriteError>,
    {
        self.write_by(space, By::Merge, record).await
    }

    /// Refuses a write outside [`Opened::write`], such as a member's grant or removal or the
    /// creation of a space, as [`Opened::write`] refuses one: on a database opened for reading
    /// without the write lock (NXS-668).
    pub(crate) fn writable(&self) -> Result<(), WriteError> {
        match self.refuses_writes() {
            true => Err(WriteError::ReadingOpen),
            false => Ok(()),
        }
    }

    async fn write_by<F>(&self, space: &SpaceId, by: By, record: F) -> Result<Written, WriteError>
    where
        F: FnOnce(&mut Write<'_, '_>) -> Result<(), WriteError>,
    {
        if self.refuses_writes() {
            return Err(WriteError::ReadingOpen);
        }
        let Some((_, held)) = self.spaces().iter().find(|(id, _)| id == space) else {
            return Err(WriteError::NotOpen(*space));
        };
        let Some(target) = held else {
            return Err(WriteError::NotHeld(*space));
        };
        write_to(target, self.kind(space), by, record).await
    }

    /// [`Opened::write`] into a space the database holds that is not one of the open spaces,
    /// such as a role session's ad-hoc space (RFC 0001, "Roles in a space"), with every check
    /// of an open space's write. Its kind is the one its marker names; a space without one takes
    /// no write.
    pub(crate) async fn write_held<F>(
        &self,
        space: &Space,
        record: F,
    ) -> Result<Written, WriteError>
    where
        F: FnOnce(&mut Write<'_, '_>) -> Result<(), WriteError>,
    {
        let kind = match space_marker::read_held(self, space).await? {
            Marked::Kind(kind) => Some(kind),
            Marked::None | Marked::Conflict => None,
        };
        write_to(space, kind, By::Anyone, record).await
    }
}

/// Writes what `record` records into `target`, a space of kind `kind`, as one change.
async fn write_to<F>(
    target: &Space,
    kind: Option<SpaceKind>,
    by: By,
    record: F,
) -> Result<Written, WriteError>
where
    F: FnOnce(&mut Write<'_, '_>) -> Result<(), WriteError>,
{
    let mut refused = None;
    let written = target
        .write(|tx| {
            let outcome = {
                let mut write = Write {
                    tx,
                    kind,
                    by,
                    written: guard::Written::default(),
                };
                record(&mut write).and_then(|()| Ok(write.written.check(kind)?))
            };
            outcome.map_err(|e| {
                refused = Some(e);
                abort(tx)
            })
        })
        .await;
    match refused {
        Some(e) => Err(e),
        None => Ok(written?),
    }
}

/// An error that makes NoCentralDB write nothing of the change. The SDK offers no way to make one,
/// so it is the error of recording a create in a collection no model can name: the empty name.
fn abort(tx: &mut Transaction<'_>) -> nocentraldb::Error {
    tx.create("", std::iter::empty())
        .expect_err("no collection is named \"\"")
}
