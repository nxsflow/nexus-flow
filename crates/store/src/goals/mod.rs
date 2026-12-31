//! Goals in the repository space and the coordination space (RFC 0005, RFC 0013 "Goals"):
//! `space` names where goals live and in which order they are read; `add` writes a goal with a key minted for it,
//! `later`, `focus` at a place in the order, or `proposed` for an agent; `status` changes a
//! goal's status and `edit` its text or its place in the order, each writing that goal alone;
//! `list` and `show` read the goals and the tickets that serve them; `rank` computes the ranks of
//! the goals in focus; `refs` resolves a goal a ticket serves, following a moved goal; `moving`
//! moves a repository goal to the coordination and adds a coordination goal's contributors, which
//! `links` reads.

mod add;
mod edit;
mod error;
mod links;
mod moving;
mod order;
pub mod rank;
mod read;
pub(crate) mod refs;
pub(crate) mod space;
mod status;
#[cfg(test)]
mod tests;
mod types;

pub use add::add;
pub use edit::edit;
pub use error::GoalError;
pub use moving::{add_contributor, move_goal};
pub(crate) use order::focus_order;
pub use read::{list, show};
pub(crate) use space::repository_goal;
pub use space::{FoundGoal, GoalScope, GoalSpace};
pub use status::{is_target_date, person_rule, status, target_date_rule};
pub use types::{
    Goal, GoalDetail, GoalEdit, GoalFilter, GoalPlace, GoalStatus, GoalTicket, MovedFrom, MovedTo,
    NewGoal, NotAGoalStatus, StatusChange,
};
