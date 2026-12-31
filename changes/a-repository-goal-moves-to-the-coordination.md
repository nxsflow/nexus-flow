---
type: feature
tickets: [NXS-640]
facade: breaking
---
`nxs goal move` moves a repository's goal to the coordination space once more repositories must
work on it, and the tickets that served it follow. A coordination goal now lists the repositories
that contribute to it.

## Problem
A goal that started in one repository and turned out to need others could only be added again in
the coordination space, by hand, and every ticket that served it had to be pointed at the new goal.
Nothing recorded which repositories were expected to contribute to a goal of the group.

## Use
`nxs goal move <goal> --consumer app [--contributor web …]`, in the checkout of the repository
whose goal it is, creates the goal in the coordination space with the same title, description,
`reachedWhen` and status, serving `app`, and sets the repository goal `moved`. A goal in focus
arrives last among the coordination's goals in focus; a person reorders it. It
prints the coordination goal: `✓ moved goal z6.4 to the coordination space as z6.9`. The tickets
that served the repository goal now serve the coordination goal, in `nxs ticket list --focus`, in
`--goal` and in `nxs goal show`, without being rewritten. Any member that may add a goal may move
one, agents included. A goal moves one way only: moving a coordination goal fails with
`goal_move_is_one_way`, and moving a goal twice with `conflict`. A move that stopped halfway is
finished by running it again, which takes the coordination goal it created rather than adding a
second one; run with another `--consumer` than that goal serves, it fails with `conflict`, naming
both. A moved goal keeps its status;
`nxs goal status` refuses to change it, and refuses `moved` for any other goal.

`nxs goal add --coordination --consumer app --contributor web --contributor api` names the
repositories likely to contribute, and `nxs goal contributor add <goal> <repository>` adds one
later; pm and people may, a role session may not, and none is removed. Every goal prints
`contributors`, and `moved_to` and `moved_from`, which name the goal it became and the goal it
came from. `nxs goal list --all` adds the moved goals. A request that names a repository goal says
to move it first. In the browser package, a goal carries `contributors`, `movedTo` and
`movedFrom`, and a ticket's goal link follows a moved goal to the coordination goal, with
`movedFrom` naming the repository goal.

For embedders, `GoalStatus` gains `Moved`, `NewGoal` gains `contributors`, `Goal` gains
`contributors`, `moved_to` and `moved_from`, `GoalError` gains `ContributorNeedsCoordination`,
`MoveIsOneWay`, `AlreadyMoved`, `MovedGoalStays` and `MovedByHand`, and `WriteError` gains
`GoalMoveIsOneWay`: a `match` that lists every variant needs arms for them, and a struct literal
that lists every field adds the new ones or ends with `..Default::default()`.
`Engine::goal_move` and `Engine::goal_contributor_add` are new. The model goes to version 25 with
`goalsGoal.movedTo`, `goalsGoal.movedFrom`, the status `moved` and the collection
`goalsContributor`, an additive change.

An older `nxs` reads a moved repository goal as `later`, so it shows the goal twice, as the
repository's goal and as the coordination's, and shows none of the contributors, until the device
updates.
