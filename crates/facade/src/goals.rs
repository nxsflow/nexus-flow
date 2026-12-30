//! The goals module on the seam (RFC 0005, "Public surfaces this RFC brings"; RFC 0013,
//! "Goals"): an open engine adds a goal to its repository space, or to the coordination space
//! `nexus-flow.toml` names, lists the goals of both, the repository's first, shows one, changes
//! its status and edits it, the counterparts of `nxs goal add`, `nxs goal list`, `nxs goal show`,
//! `nxs goal status` and `nxs goal edit`. A goal is named by key or object id in the repository
//! space first, then the coordination space; a key both hold is refused with
//! [`GoalError::AmbiguousGoal`].
//!
//! [`GoalError::AmbiguousGoal`]: nexus_flow_store::goals::GoalError::AmbiguousGoal

use nexus_flow_store::goals::{
    self, Goal, GoalDetail, GoalEdit, GoalFilter, GoalScope, NewGoal, StatusChange,
};

use crate::engine::{Engine, Error};

impl Engine {
    /// Adds `goal` to the repository space, or with `goal.coordination` to the coordination
    /// space, with a key minted for it there, as one change, and returns it with its place in the
    /// order (RFC 0005, "Status"; RFC 0013, "Goals"). In the repository space its key shares one
    /// numbering with the tickets. A coordination goal needs `goal.consumer`, the repository it
    /// serves, and a repository goal takes none. A person's device adds it `later`, or `focus` at
    /// the place `goal.focus` names; an agent or a sub-agent adds it `proposed`, and is refused
    /// `focus` with [`GoalError::GoalChangeNeedsAPerson`]. With `goal.coordination` and no
    /// coordination space it fails with [`GoalError::NoCoordinationSpace`]. A refusal writes
    /// nothing.
    ///
    /// [`GoalError::GoalChangeNeedsAPerson`]: nexus_flow_store::goals::GoalError::GoalChangeNeedsAPerson
    /// [`GoalError::NoCoordinationSpace`]: nexus_flow_store::goals::GoalError::NoCoordinationSpace
    pub async fn goal_add(&self, goal: NewGoal) -> Result<Goal, Error> {
        Ok(goals::add(&self.opened, goal).await?)
    }

    /// Moves the repository goal `goal` to the coordination space (RFC 0013, "Moving a goal to
    /// the coordination", `nxs goal move`): creates it there serving the repository named
    /// `consumer`, with the repositories named `contributors`, and sets the repository goal
    /// `moved`. Tickets are left as they are; a reader follows the move. There is no move back:
    /// `goal_move_is_one_way`. Returns the coordination goal.
    pub async fn goal_move(
        &self,
        goal: &str,
        consumer: Option<&str>,
        contributors: &[String],
    ) -> Result<Goal, Error> {
        Ok(goals::move_goal(&self.opened, goal, consumer, contributors).await?)
    }

    /// Adds the repository named `repository` to the contributors of the coordination goal
    /// `goal` (RFC 0013, `nxs goal contributor add`); a contributor is never removed. Returns the
    /// goal.
    pub async fn goal_contributor_add(&self, goal: &str, repository: &str) -> Result<Goal, Error> {
        Ok(goals::add_contributor(&self.opened, goal, repository).await?)
    }

    /// The goals that `filter` names (RFC 0005, `nxs goal list`): the repository space's, then
    /// the coordination space's, or those of `filter.scope` only; in each, the goals in focus in
    /// their order, then the `proposed` and `later` ones, longest-standing first; `filter.all` adds the `reached`, `dropped` and `moved` ones, and `filter.statuses` gives
    /// the goals of those statuses instead. Each goal's `position` is its place in the order,
    /// and its `tickets` the number of this repository's tickets that serve it, `None` without a
    /// repository space.
    pub async fn goals(&self, filter: &GoalFilter) -> Result<Vec<Goal>, Error> {
        Ok(goals::list(&self.opened, filter).await?)
    }

    /// The goal `goal`, by key or object id, with the tickets of this repository that serve it,
    /// as `Engine::tickets` with the `goal` filter lists them (RFC 0005, `nxs goal show`); fails
    /// with [`GoalError::GoalNotFound`] for a goal neither space holds.
    ///
    /// [`GoalError::GoalNotFound`]: nexus_flow_store::goals::GoalError::GoalNotFound
    pub async fn goal(&self, goal: &str) -> Result<GoalDetail, Error> {
        self.goal_in(goal, GoalScope::Any).await
    }

    /// [`Engine::goal`], looking for the goal in the spaces `scope` allows only: what
    /// `nxs goal show --coordination` reads, and the browser package's `goal(spaceId, key)`.
    pub async fn goal_in(&self, goal: &str, scope: GoalScope) -> Result<GoalDetail, Error> {
        Ok(goals::show(&self.opened, goal, scope).await?)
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
    /// focus"). Any member edits the text of a `proposed` goal; an agent or a sub-agent that edits
    /// the title, description, `reached_when` or consumer of any other goal, or moves a goal, is
    /// refused with [`GoalError::GoalChangeNeedsAPerson`] (RFC 0013, "Goals"). `edit.consumer`
    /// names the repository a coordination goal serves. A refusal writes nothing.
    ///
    /// [`GoalError::GoalChangeNeedsAPerson`]: nexus_flow_store::goals::GoalError::GoalChangeNeedsAPerson
    pub async fn goal_edit(&self, goal: &str, edit: GoalEdit) -> Result<Goal, Error> {
        Ok(goals::edit(&self.opened, goal, edit).await?)
    }
}
