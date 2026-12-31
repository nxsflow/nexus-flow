//! nexus-flow's storage crate (RFC 0001, "The library seam", new: `store`). It is the only crate
//! that depends on NoCentralDB's Rust SDK; every other crate reaches NoCentralDB through it. It
//! will hold the model, opening member databases, members and role records, sync and derived
//! state. It is not public: the facade re-exports what an embedder needs, never the SDK whole.

use nocentraldb as _;

pub mod board;
pub mod challenge;
mod clock;
pub mod config;
pub mod coordination;
pub mod coordination_default;
pub mod coordination_keys;
pub mod data_dir;
#[cfg(not(target_arch = "wasm32"))]
pub mod database_lock;
pub mod decisions;
mod derived;
pub mod device;
pub mod device_account;
pub mod device_join;
pub mod factory;
pub mod genesis_text;
mod git;
pub mod goal_move_guard;
pub mod goals;
pub mod id;
mod member_delete;
pub mod member_select;
pub mod members;
pub mod memory;
pub mod memory_exists;
pub mod memory_pairing;
pub mod memory_recovery;
pub mod memory_repository;
pub mod memory_spaces;
pub mod migration;
pub mod model;
mod not_added;
mod open;
pub mod opened;
pub mod origin;
pub mod pairing_catch_up;
pub mod pairing_confirmed;
pub mod pairing_requests;
mod read;
pub mod repo_root;
pub mod requests;
pub mod session;
pub mod session_space;
pub mod space;
pub mod space_coordination;
pub mod space_find;
pub mod space_kind;
pub mod space_marker;
pub mod space_merge;
pub mod space_merge_guard;
pub mod space_move;
pub mod status;
pub mod subscribe;
pub mod sync;
#[cfg(any(test, feature = "test-support"))]
pub mod testing;
pub mod tickets;
pub mod token_relay;
mod unheld;
pub mod write;
pub mod write_once;
