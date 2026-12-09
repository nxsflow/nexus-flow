//! The status module on the seam (RFC 0007, "The library seam"): an open engine gathers the draft
//! of a note and writes a note, the counterparts of `nxs status draft` and `nxs status write`.
//! There is deliberately no symbol that changes or deletes a note.

use nexus_flow_store::status::draft::{self, DraftOptions, StatusDraft};
use nexus_flow_store::status::note::{NewStatusNote, WrittenNote};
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
    /// and `author` are the store's. Returns the note as stored, and the other notes of its day
    /// that no note corrects, which `nxs status write` warns about.
    pub async fn status_write(&self, note: NewStatusNote) -> Result<WrittenNote, Error> {
        Ok(write::write(&self.opened, note).await?)
    }
}
