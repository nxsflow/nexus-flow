//! The factory module (RFC 0013, "The factory lives in the spaces"): a repository's or a
//! coordination's rules live in a factory space of their own, where no agent is a writer. This
//! module holds the store's guards on that space's history ([`guard`]), and the record by which
//! the space it belongs to finds it ([`record`]).

pub mod change;
pub mod compare;
pub mod copies;
pub mod copy;
pub mod diff;
pub mod export;
pub mod guard;
pub mod import;
pub mod install;
pub mod outline;
pub mod prime;
pub mod proposal;
pub mod read;
pub mod record;
pub mod space;
pub mod text;
pub mod version;
