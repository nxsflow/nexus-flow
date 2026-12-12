//! `nxs status list`, `show` and `waiting` (RFC 0007, "Reading notes", "Derived state", "What
//! manufakt.io reads"): the notes of the repository space through `statusNote.byDate`, or of
//! every space the member holds through `byDateAcrossSpaces`, newest day first, each read with
//! its derived state from the reader's own copy ([`super::stored`]).
//!
//! A note is corrected when a note of its space names it in `corrects`. A list shows every note
//! no note corrects, so two uncorrected notes of one day both show, and with `all` the corrected
//! ones too. The note of a day is the one note of that date no note corrects; when two are,
//! `show` refuses with `ambiguous_note` and lists them, and takes a note's object id instead.
//! What waits for the owner is every `waits` line still open of each space's newest note no note
//! corrects, then the tickets of the owner's queue that no such line names.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, BTreeSet};

use nocentraldb::{Object, ObjectId, Space};

use super::draft::{BY_DATE, NOTES};
use super::lines::{cut, ItemKind};
use super::note::{NoteItem, NoteRef, NoteTarget, StatusNote};
use super::now::Home;
use super::{stored, StatusError};
use crate::decisions::date::is_date;
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::tickets::{self, TicketQuery};

const ACROSS_SPACES: &str = "byDateAcrossSpaces";

/// What `nxs status list` selects (RFC 0007, "The library seam").
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StatusFilter {
    /// Only the notes of this day or later, `YYYY-MM-DD`.
    pub since: Option<String>,
    /// Only the notes of this day or earlier, `YYYY-MM-DD`.
    pub until: Option<String>,
    /// At most this many notes; [`DEFAULT_LIMIT`] when `None`.
    pub limit: Option<usize>,
    /// Corrected notes too.
    pub all: bool,
    /// The notes of every space the member holds, through `byDateAcrossSpaces`.
    pub all_spaces: bool,
    /// One row per note: `nxs status list --index`. The notes are read in full all the same, so
    /// a row can count its `waits` lines that are still open.
    pub index: bool,
}

/// How many notes `nxs status list` shows without `--limit`.
pub const DEFAULT_LIMIT: usize = 30;

/// Which note `nxs status show` prints.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum NoteKey {
    /// The note of the newest day.
    #[default]
    Newest,
    /// The note of this day, `YYYY-MM-DD`.
    Date(String),
    /// The note with this object id, corrected or not.
    Id(String),
}

/// One entry of `nxs status waiting`: a `waits` line still open, with its note, or a ticket of
/// the owner's queue that no such line names, with `note` `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingItem {
    /// The space it waits in.
    pub space: String,
    /// The note whose line it is; `None` for a ticket of the owner's queue.
    pub note: Option<WaitingNote>,
    pub item: NoteItem,
}

/// The note a waiting line is read from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitingNote {
    pub id: String,
    pub date: String,
}

/// The notes `filter` selects, newest day first; `corrected` is left empty.
pub async fn notes(opened: &Opened, filter: &StatusFilter) -> Result<Vec<StatusNote>, StatusError> {
    for day in [&filter.since, &filter.until].into_iter().flatten() {
        if !is_date(day) {
            return Err(StatusError::NotADate { text: day.clone() });
        }
    }
    let reader = Reader::new(opened, filter.all_spaces).await?;
    let limit = filter.limit.unwrap_or(DEFAULT_LIMIT);
    let mut notes = Vec::new();
    for (space, object) in &reader.rows {
        if notes.len() >= limit {
            break;
        }
        if !filter.all && reader.corrected.contains(&object.id()) {
            continue;
        }
        let date = object.get::<&str>("date")?.unwrap_or_default();
        let after = filter.since.as_deref().is_none_or(|since| date >= since);
        let before = filter.until.as_deref().is_none_or(|until| date <= until);
        if after && before {
            notes.push(reader.read(space, object).await?);
        }
    }
    Ok(notes)
}

/// The note `key` names, with the notes it corrects under `corrected`, newest first.
pub async fn note(opened: &Opened, key: &NoteKey) -> Result<StatusNote, StatusError> {
    let reader = Reader::new(opened, false).await?;
    let mut note = match key {
        NoteKey::Id(text) => return by_id(opened, text).await,
        NoteKey::Date(date) if !is_date(date) => {
            return Err(StatusError::NotADate { text: date.clone() })
        }
        NoteKey::Date(date) => reader.of_day(date).await?,
        NoteKey::Newest => {
            let newest = reader
                .uncorrected()
                .next()
                .ok_or_else(|| StatusError::NoNote {
                    key: "in this repository space".to_owned(),
                })?;
            let date = newest.1.get::<&str>("date")?.unwrap_or_default().to_owned();
            reader.of_day(&date).await?
        }
    };
    note.corrected = reader.corrected_chain(&note).await?;
    Ok(note)
}

/// The note with the object id `text`, corrected or deleted or not, in the repository space or
/// else in any space the member holds.
pub(super) async fn by_id(opened: &Opened, text: &str) -> Result<StatusNote, StatusError> {
    let unknown = || StatusError::NoNote {
        key: format!("with the id {text}"),
    };
    let id = text.parse::<ObjectId>().map_err(|_| unknown())?;
    let reader = Reader::new(opened, false).await?;
    let mut spaces = vec![reader.own];
    spaces.extend(
        opened
            .copies()
            .await?
            .into_iter()
            .map(|(space, _)| space)
            .filter(|space| *space != reader.own),
    );
    for space in spaces {
        let Some(held) = opened.copy(&space).await? else {
            continue;
        };
        if let Some(object) = held.get(NOTES, id).await? {
            let home = Home {
                space,
                held: &held,
                own: space == reader.own,
            };
            let mut note = stored::read(opened, &home, &object).await?;
            note.corrected = corrected_chain(&home, &object).await?;
            return Ok(note);
        }
    }
    Err(unknown())
}

/// What waits for the owner now: the `waits` lines still open of the newest note no note
/// corrects, of the repository space or of each space with `all_spaces`, in the order the notes
/// are read, then the tickets of the owner's queue that no such line names, in the queue's order.
pub async fn waiting(opened: &Opened, all_spaces: bool) -> Result<Vec<WaitingItem>, StatusError> {
    let reader = Reader::new(opened, all_spaces).await?;
    let mut seen = BTreeSet::new();
    let mut waiting = Vec::new();
    for (space, object) in reader.uncorrected() {
        if !seen.insert(*space) {
            continue;
        }
        let note = reader.read(space, object).await?;
        for item in note.items {
            if item.kind == ItemKind::Waits && item.open == Some(true) {
                waiting.push(WaitingItem {
                    space: note.space.clone(),
                    note: Some(WaitingNote {
                        id: note.id.clone(),
                        date: note.date.clone(),
                    }),
                    item,
                });
            }
        }
    }
    let own = reader.own.to_string();
    let named: BTreeSet<String> = waiting
        .iter()
        .filter(|w| w.space == own)
        .filter_map(|w| match &w.item.target {
            Some(NoteTarget::Ticket { id, .. }) => Some(id.clone()),
            _ => None,
        })
        .collect();
    let queue = tickets::list(
        opened,
        TicketQuery {
            owner: true,
            ..TicketQuery::default()
        },
    )
    .await?
    .items;
    let unnamed = queue.into_iter().filter(|t| !named.contains(&t.id));
    for (ticket, position) in unnamed.zip(1..) {
        waiting.push(WaitingItem {
            space: own.clone(),
            note: None,
            item: NoteItem {
                kind: ItemKind::Waits,
                position,
                text: cut(&ticket.title),
                target: Some(NoteTarget::Ticket {
                    id: ticket.id,
                    label: ticket.key,
                    status: ticket.status,
                    done: ticket.derived.done,
                    on_main: ticket.derived.on_main,
                }),
                open: Some(true),
            },
        });
    }
    Ok(waiting)
}

/// The notes a read goes through, in index order, with the copies of their spaces and the notes
/// some note corrects.
struct Reader<'a> {
    opened: &'a Opened,
    /// The repository space the engine opened.
    own: SpaceId,
    /// Every note not deleted, newest day first, with its space.
    rows: Vec<(SpaceId, Object)>,
    /// The notes a note names in `corrects`.
    corrected: BTreeSet<ObjectId>,
    copies: BTreeMap<SpaceId, Space>,
}

impl<'a> Reader<'a> {
    async fn new(opened: &'a Opened, all_spaces: bool) -> Result<Reader<'a>, StatusError> {
        let (own, held) = tickets::repository_space(opened)?;
        let objects = if all_spaces {
            opened.find_across(NOTES, ACROSS_SPACES).await?
        } else {
            opened.find(&own, NOTES, BY_DATE, Vec::new()).await?
        };
        let mut rows = Vec::new();
        let mut corrected = BTreeSet::new();
        let mut copies = BTreeMap::from([(own, held.clone())]);
        for object in objects.into_iter().filter(|o| !o.deleted()) {
            if let Some(older) = object.get::<ObjectId>("corrects")? {
                corrected.insert(older);
            }
            let space = SpaceId(object.space());
            if let Entry::Vacant(slot) = copies.entry(space) {
                if let Some(copy) = opened.copy(&space).await? {
                    slot.insert(copy);
                }
            }
            rows.push((space, object));
        }
        Ok(Reader {
            opened,
            own,
            rows,
            corrected,
            copies,
        })
    }

    /// The notes no note corrects, in index order.
    fn uncorrected(&self) -> impl Iterator<Item = &(SpaceId, Object)> {
        self.rows
            .iter()
            .filter(|(_, object)| !self.corrected.contains(&object.id()))
    }

    async fn read(&self, space: &SpaceId, object: &Object) -> Result<StatusNote, StatusError> {
        let held = self
            .copies
            .get(space)
            .ok_or_else(|| StatusError::Database {
                message: format!("the database holds no copy of the space {space}"),
            })?;
        let home = Home {
            space: *space,
            held,
            own: *space == self.own,
        };
        stored::read(self.opened, &home, object).await
    }

    /// The one note of `date` in the repository space that no note corrects.
    async fn of_day(&self, date: &str) -> Result<StatusNote, StatusError> {
        let mut of_day = Vec::new();
        for (space, object) in self.uncorrected() {
            if object.get::<&str>("date")? == Some(date) {
                of_day.push((space, object));
            }
        }
        match of_day.as_slice() {
            [] => Err(StatusError::NoNote {
                key: format!("of {date}"),
            }),
            [(space, object)] => self.read(space, object).await,
            many => Err(StatusError::AmbiguousNote {
                date: date.to_owned(),
                notes: many
                    .iter()
                    .map(|(_, o)| -> Result<NoteRef, StatusError> {
                        Ok(NoteRef {
                            id: o.id().to_string(),
                            headline: o.get::<&str>("headline")?.unwrap_or_default().to_owned(),
                        })
                    })
                    .collect::<Result<_, _>>()?,
            }),
        }
    }

    async fn corrected_chain(&self, note: &StatusNote) -> Result<Vec<NoteRef>, StatusError> {
        let space = self.own;
        let held = &self.copies[&space];
        let home = Home {
            space,
            held,
            own: true,
        };
        let id = note
            .id
            .parse::<ObjectId>()
            .map_err(|_| StatusError::NoNote {
                key: format!("with the id {}", note.id),
            })?;
        match held.get(NOTES, id).await? {
            Some(object) => corrected_chain(&home, &object).await,
            None => Ok(Vec::new()),
        }
    }
}

/// The notes `object` corrects, following `corrects` back, newest first.
async fn corrected_chain(home: &Home<'_>, object: &Object) -> Result<Vec<NoteRef>, StatusError> {
    let mut chain = Vec::new();
    let mut seen = BTreeSet::from([object.id()]);
    let mut next = object.get::<ObjectId>("corrects")?;
    while let Some(id) = next.filter(|id| seen.insert(*id)) {
        chain.push(stored::reference(home, id).await?);
        next = match home.held.get(NOTES, id).await? {
            Some(older) => older.get::<ObjectId>("corrects")?,
            None => None,
        };
    }
    Ok(chain)
}
