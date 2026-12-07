//! The decisions module's part of the store (RFC 0003): writing a decision ([`add`]) with the
//! checks of "Writing a decision", its handle ([`handle`]), its ticket labels ([`labels`]) and its
//! date ([`date`]), reading decisions by a filter or a key ([`list`], [`list_full`], [`show`]),
//! what is derived for it on read, superseded by, in force and on main
//! ([`derived`]), and the write-once guard over its four collections ([`guard`]).

mod add;
pub mod date;
mod derived;
mod error;
pub mod guard;
pub mod handle;
pub mod labels;
mod read;
mod types;

pub(crate) use add::is_topic;
pub use add::{add, with_handle};
pub use derived::{derived, superseded, Derived};
pub use error::DecisionError;
pub use read::{list, list_full, show};
pub use types::{
    Decision, DecisionFilter, DecisionIndexLine, DecisionKey, Linked, NewDecision, Subject,
    SubjectKind,
};
