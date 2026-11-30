//! The goals module on the seam (RFC 0005, "Public surfaces this RFC brings"): an open engine
//! adds a goal to the coordination space `nexus-flow.toml` names, the counterpart of
//! `nxs goal add`.

use nexus_flow_store::goals::{self, Goal, NewGoal};

use crate::engine::{Engine, Error};

impl Engine {
    /// Adds `goal` to the coordination space, with a key minted for it there, as one change, and
    /// returns it with its place in the order (RFC 0005, "Status"). A person's device adds it
    /// `later`, or `focus` at the place `goal.focus` names; an agent or a sub-agent adds it
    /// `proposed`, and is refused `focus` with [`GoalError::GoalChangeNeedsAPerson`]. Without a
    /// coordination space it fails with [`GoalError::NoCoordinationSpace`]. A refusal writes
    /// nothing.
    ///
    /// [`GoalError::GoalChangeNeedsAPerson`]: nexus_flow_store::goals::GoalError::GoalChangeNeedsAPerson
    /// [`GoalError::NoCoordinationSpace`]: nexus_flow_store::goals::GoalError::NoCoordinationSpace
    pub async fn goal_add(&self, goal: NewGoal) -> Result<Goal, Error> {
        Ok(goals::add(&self.opened, goal).await?)
    }
}
