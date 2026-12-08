//! The derived state the storage crate computes on read, in memory, and never stores (RFC 0001,
//! "Derived state"): RFC 0001's stop-gap until NoCentralDB computes reach (R7, NEX-41). "On main"
//! ([`on_main`]) is read from the checkout's local git, through the titles of the base branch's
//! commits ([`titles`]); `ready`, `blocked` and `deferred` ([`readiness`]) from whether each
//! dependency is resolved, whether the ticket is in a dependency cycle ([`cycle`]) and whether
//! the request it waits for blocks it ([`request_block`]); the ticket's [`flags`]; and its
//! [`focus`], from the walk over epics and dependencies.

pub(crate) mod cycle;
pub(crate) mod flags;
pub(crate) mod focus;
pub(crate) mod on_main;
pub(crate) mod readiness;
pub(crate) mod request_block;
pub(crate) mod search;
pub(crate) mod titles;
