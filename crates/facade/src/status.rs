//! The status module on the seam (RFC 0007, "The library seam", "What manufakt.io reads"): an
//! open engine gathers the draft of a note, writes a note, and reads the notes, one note and what
//! waits for the owner, the counterparts of `nxs status draft`, `write`, `list`, `show` and
//! `waiting`. There is deliberately no symbol that changes or deletes a note.

use nexus_flow_store::status::draft::{self, DraftOptions, StatusDraft};
use nexus_flow_store::status::note::{NewStatusNote, StatusNote, WrittenNote};
use nexus_flow_store::status::read::{self, NoteKey, StatusFilter, WaitingItem};
use nexus_flow_store::status::write;

use crate::engine::{Engine, Error};

impl Engine {
    /// Gathers the draft of a note from the local copy, as `nxs status draft` prints it (RFC
    /// 0007, "Writing a note"): the period and the day `options` gives or their defaults, the
    /// lines gathered without judgement, the health the rule computes with the goals it went by,
    /// and where the template is. The same copy, period and options give the same draft.
    pub async fn status_draft(&self, options: &DraftOptions) -> Result<StatusDraft, Error> {
        Ok(draft::draft(&self.opened, options).await?)
    }

    /// Writes a note and its lines as one change, after the checks of "Writing a note", as `nxs
    /// status write` does: the health is computed again for the note's period, and `repository`
    /// and `author` are the store's. Returns the note as stored, read as `status_note` reads it,
    /// and the other notes of its day that no note corrects, which `nxs status write` warns about.
    pub async fn status_write(&self, note: NewStatusNote) -> Result<WrittenNote, Error> {
        Ok(write::write(&self.opened, note).await?)
    }

    /// The notes `filter` selects, newest day first, as `nxs status list` prints them (RFC 0007,
    /// "Reading notes"): the notes no note corrects, or every note with `all`, of the repository
    /// space or, with `all_spaces`, of every space the member holds, each with its lines' targets
    /// read now from this member's copy.
    pub async fn status_notes(&self, filter: &StatusFilter) -> Result<Vec<StatusNote>, Error> {
        Ok(read::notes(&self.opened, filter).await?)
    }

    /// One note, as `nxs status show` prints it: by object id, the note of a day, or the note of
    /// the newest day, with the notes it corrects under `corrected`. A day with two notes that no
    /// note corrects is `StatusError::AmbiguousNote`, which lists them.
    pub async fn status_note(&self, key: &NoteKey) -> Result<StatusNote, Error> {
        Ok(read::note(&self.opened, key).await?)
    }

    /// What waits for the owner now, as `nxs status waiting` prints it: every `waits` line of the
    /// newest note of the repository space, or of each space with `all_spaces`, that is still
    /// open, then every ticket of the owner's queue that no such line names.
    pub async fn status_waiting(&self, all_spaces: bool) -> Result<Vec<WaitingItem>, Error> {
        Ok(read::waiting(&self.opened, all_spaces).await?)
    }
}
