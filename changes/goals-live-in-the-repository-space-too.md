---
type: breaking
tickets: [NXS-640]
facade: breaking
---
`nxs goal add` now writes the goal into the repository space, where it wrote into the coordination
space before: add `--coordination --consumer <repository>` for a goal of the group. For a person,
its first line names the space it wrote to, every time.

## Problem
Every goal lived in the coordination space, so a repository without a coordination had no goals,
and a goal only one repository works on sat among the group's goals, where every repository of the
group saw it and ranked by it.

## Use
`nxs goal add --title "Ship the beta"` adds a goal to the repository space, in a repository with or
without a coordination, and prints `✓ added goal z6.4 to the repository space`. Its key shares one
numbering with the repository's tickets. `nxs goal add --coordination --consumer app --title …`
adds a goal of the coordination space; `--consumer` names the repository it serves, by its name in
the coordination space (`nxs repository list`), and a coordination goal needs one. `nxs goal edit
<goal> --consumer app` adds the consumer to a coordination goal added before goals named one;
those show `consumer: null` until then.

Every goal now prints `space`, `repository` or `coordination`, and `consumer`. `nxs goal list`
gives the repository's goals, then the coordination's, each in its own order; `--coordination`
gives the coordination's only. `nxs goal show`, `status` and `edit` look for a key in the
repository space, then the coordination space. A key both spaces hold, minted by one member in
each, fails with `ambiguous_key`, naming both goals with their titles and ids: name the goal by its
id, or add `--coordination` for the coordination's. `nxs prime` lists the repository's goals before
the coordination's, and a ticket's focus ranks by the repository's goals in focus first, then the
coordination's.

A ticket may serve a repository goal. A request serves a coordination goal only: naming a
repository goal fails with `validation`, which says so. An agent or a sub-agent may add a
`proposed` goal to the repository space, and changes the title, description, `reachedWhen` or
consumer of a goal that is not `proposed` no longer: only a person does, as for its status.

A device on an older `nxs` keeps a repository's goals when it syncs, and shows a coordination
goal's consumer once it has updated. An older `nxs` does not count goal keys when it numbers a
ticket, so update every device that works in the repository.

## Migration
A script that adds a group's goal with `nxs goal add` adds `--coordination --consumer
<repository>`; without them the goal goes into the repository space. A script that names a
coordination goal by key adds `--coordination` where the repository space may hold the same key.
An agent that edited the text of a goal in focus or later asks a person.

For embedders, `NewGoal` gains `coordination` and `consumer`, `GoalEdit` gains `consumer`,
`GoalFilter` gains `scope`, and `Goal` gains `space` and `consumer`; a struct literal that lists
every field adds them, or ends with `..Default::default()`. `GoalError` gains `NoRepositorySpace`,
`ConsumerNeedsCoordination`, `ConsumerNotFound` and `AmbiguousGoal`, and `RequestError` gains
`RepositoryGoal`: a `match` that lists every variant needs arms for them. `Engine::goal_in` reads a
goal in the spaces a `GoalScope` names; `Engine::goal` now looks in both. The model goes to version
24 with `goalsGoal.consumer`, an additive change.
