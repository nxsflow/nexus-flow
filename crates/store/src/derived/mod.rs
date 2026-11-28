//! The derived state the storage crate computes on read, in memory, and never stores (RFC 0001,
//! "Derived state"): RFC 0001's stop-gap until NoCentralDB computes reach (R7, NEX-41). "On main"
//! ([`on_main`]) is read from the checkout's local git, through the titles of the base branch's
//! commits ([`titles`]).

pub(crate) mod on_main;
pub(crate) mod titles;
