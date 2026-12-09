//! The goals module on the seam (RFC 0005, "Public surfaces this RFC brings"): an open engine
//! adds a goal to the coordination space `nexus-flow.toml` names, changes its status and edits
//! it, the counterparts of `nxs goal add`, `nxs goal status` and `nxs goal edit`.

use nexus_flow_store::goals::{self, Goal, GoalEdit, NewGoal, StatusChange};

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

    /// Sets the status of the goal `goal`, by key or object id, as `change` says, writing that
    /// goal alone, and returns it with its place in the order (RFC 0005, "Status"). A goal that
    /// goes into focus goes last, or next to the goal `change.place` names; one that leaves focus
    /// loses its rank. An agent or a sub-agent may set `proposed` only, and is refused anything
    /// else with [`GoalError::GoalChangeNeedsAPerson`]. A refusal writes nothing.
    ///
    /// [`GoalError::GoalChangeNeedsAPerson`]: nexus_flow_store::goals::GoalError::GoalChangeNeedsAPerson
    pub async fn goal_status(&self, goal: &str, change: StatusChange) -> Result<Goal, Error> {
        Ok(goals::status(&self.opened, goal, change).await?)
    }

    /// Edits the goal `goal`, by key or object id: the text fields `edit` gives, and its place
    /// among the goals in focus, writing that goal alone (RFC 0005, "The order of the goals in
    /// focus"). Any member edits the text; an agent or a sub-agent that moves a goal is refused
    /// with [`GoalError::GoalChangeNeedsAPerson`]. A refusal writes nothing.
    ///
    /// [`GoalError::GoalChangeNeedsAPerson`]: nexus_flow_store::goals::GoalError::GoalChangeNeedsAPerson
    pub async fn goal_edit(&self, goal: &str, edit: GoalEdit) -> Result<Goal, Error> {
        Ok(goals::edit(&self.opened, goal, edit).await?)
    }
}
