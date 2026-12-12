//! `nxs status list`, `show` and `waiting` (RFC 0007, "Reading notes", "Derived state", "What
//! manufakt.io reads"): the notes of the repository space, or of every space the member holds,
//! newest day first, each read with its derived state from the reader's own copy.

use super::note::{NoteItem, StatusNote};
use super::StatusError;
use crate::opened::Opened;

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

/// The notes `filter` selects, newest day first.
pub async fn notes(
    _opened: &Opened,
    _filter: &StatusFilter,
) -> Result<Vec<StatusNote>, StatusError> {
    Ok(Vec::new())
}

/// The note `key` names, with the notes it corrects.
pub async fn note(_opened: &Opened, key: &NoteKey) -> Result<StatusNote, StatusError> {
    Err(StatusError::NoNote {
        key: format!("{key:?}"),
    })
}

/// What waits for the owner now.
pub async fn waiting(_opened: &Opened, _all_spaces: bool) -> Result<Vec<WaitingItem>, StatusError> {
    Ok(Vec::new())
}
