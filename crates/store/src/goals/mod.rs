//! Goals in the coordination space (RFC 0005): `add` writes a goal with a key minted for it,
//! `later`, `focus` at a place in the order, or `proposed` for an agent; `status` changes a
//! goal's status and `edit` its text or its place in the order, each writing that goal alone;
//! `rank` computes the ranks of the goals in focus; `refs` resolves a goal a ticket serves.

mod add;
mod edit;
mod error;
mod order;
pub mod rank;
pub(crate) mod refs;
mod status;
#[cfg(test)]
mod tests;
mod types;

pub use add::add;
pub use edit::edit;
pub use error::GoalError;
pub use status::{person_rule, status};
pub use types::{Goal, GoalEdit, GoalPlace, GoalStatus, NewGoal, NotAGoalStatus, StatusChange};
