//! The replay of v1's op log into the repository space (RFC 0008, "How the ops are replayed").
//!
//! [`fold`] folds the ops one at a time with v1's own reducers, so the move writes, for each op,
//! the difference it made to v1's views rather than its raw effect.

pub mod dropped;
pub mod flow;
pub mod fold;
pub mod memories;
pub(crate) mod notes;
pub(crate) mod record;
