//! The move of a v1 workspace into NoCentralDB (RFC 0008): reads v1's data and replays it into a space.

pub mod catch_up;
pub mod closed_items;
pub mod command;
pub mod decision_files;
pub mod marker;
pub mod pending;
pub mod replay;
pub mod report;
pub mod run;
pub mod undo;
pub mod v1_reader;
pub mod verify;

/// A v1 workspace for the tests of the crates above this one.
#[cfg(feature = "test-support")]
pub mod testing;
