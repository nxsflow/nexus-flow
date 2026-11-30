//! Goals in the coordination space (RFC 0005): `add` writes a goal with a key minted for it,
//! `later`, `focus` at a place in the order, or `proposed` for an agent; `rank` computes the
//! ranks of the goals in focus.

mod add;
mod error;
mod order;
pub mod rank;
mod types;

pub use add::add;
pub use error::GoalError;
pub use types::{Goal, GoalPlace, GoalStatus, NewGoal, NotAGoalStatus};
