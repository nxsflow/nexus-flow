//! Verifying a run (RFC 0008, "Verifying").

/// A mismatch about a ticket.
pub const KIND_TICKET: &str = "ticket";
/// A ticket's title.
pub const FIELD_TITLE: &str = "title";

/// One difference between v1's fold and the space.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mismatch {
    pub kind: String,
    pub item: String,
    pub field: String,
    pub v1: Option<String>,
    pub space: Option<String>,
}
