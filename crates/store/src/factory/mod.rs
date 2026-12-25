//! The factory module (RFC 0013, "The factory lives in the spaces"): a repository's or a
//! coordination's rules live in a factory space of their own, where no agent is a writer. This
//! module holds the store's guards on that space's history ([`guard`]).

pub mod guard;
