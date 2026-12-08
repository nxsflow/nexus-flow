//! `nxs status write` (RFC 0007, "Writing a note", "Correcting a note").

use super::note::{NewStatusNote, WrittenNote};
use super::StatusError;
use crate::opened::Opened;

/// Checks `new` and writes it into the repository space of `opened`.
pub async fn write(_opened: &Opened, _new: NewStatusNote) -> Result<WrittenNote, StatusError> {
    Err(StatusError::Database {
        message: "not written yet".to_owned(),
    })
}
