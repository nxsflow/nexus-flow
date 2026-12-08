//! The status module on the seam (RFC 0007, "The library seam"): an open engine gathers the draft
//! of a note, the counterpart of `nxs status draft`. There is deliberately no symbol that changes
//! or deletes a note.

use nexus_flow_store::status::draft::{self, DraftOptions, StatusDraft};

use crate::engine::{Engine, Error};

impl Engine {
    /// Gathers the draft of a note from the local copy, as `nxs status draft` prints it (RFC
    /// 0007, "Writing a note"): the period and the day `options` gives or their defaults, the
    /// lines gathered without judgement, the health the rule computes with the goals it went by,
    /// and where the template is. The same copy, period and options give the same draft.
    pub async fn status_draft(&self, options: &DraftOptions) -> Result<StatusDraft, Error> {
        Ok(draft::draft(&self.opened, options).await?)
    }
}
