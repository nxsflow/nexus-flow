---
type: feature
tickets: [NXS-149]
facade: changed
---
`nxs goal list` lists the goals of the coordination space, and `nxs goal show` shows one with this repository's tickets that serve it.

## Problem
A goal could be added, moved and given a status, but there was no way to read the goals back, see their order, or see which tickets work towards one.

## Use
`nxs goal list` prints the goals in focus in their order, each with its `position` (`1` for the first), then the `proposed` and `later` goals, longest-standing first. `--all` adds the `reached` and `dropped` goals, and `--status <status>`, repeated for several, lists only those statuses. Each goal carries `tickets`, the number of this repository's tickets that serve it, or `null` when the database holds no repository space. `nxs goal show <goal>` takes a key or an object id and prints the goal with `description` and its `tickets` as a list, each with `id`, `key`, `title`, `status`, `ready`, `done` and `on_main`, the tickets `nxs ticket list --goal <goal>` lists; `requests` is `[]` for now. `nxs goal status` and `nxs goal edit` print the goal as `nxs goal show` does, so their `tickets` now lists the tickets that serve it instead of none. Both print JSON by default and Markdown with `--md`. On the library seam, `Engine::goals` takes a `GoalFilter` and `Engine::goal` returns a `GoalDetail` with `GoalTicket`s.
