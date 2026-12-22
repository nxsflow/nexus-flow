---
type: fix
tickets: [NXS-595]
introduced: 0.702.0-alpha.18
facade: none
---
`nxs ticket next` and the other ticket lists answer in a fraction of a second on a board of a
hundred or more tickets, instead of taking several seconds.

## Symptom
`nxs ticket next` took several seconds before it printed, at high CPU and with no network wait, on
a board of about 140 tickets; `nxs ticket list`, the lanes, `show` and `search` were slow the same
way.

## When
A board whose tickets depend on one another in chains and carry work links, read in a git
checkout; the deeper the chains and the more PRs and branches were linked, the slower it got.

## Cause
For each ticket, the read fetched and derived every dependency again and walked the dependency
graph one stored ticket at a time, so the work grew with the depth of the dependencies. And to
tell whether a work link was on main it started two `git` processes per link, again for every
ticket that depends on it: about a thousand per `ticket next`.

## Fix
A read now fetches and derives each ticket once, and reads the checkout's branches and the commits
reachable from the base branch once, with a fixed handful of `git` commands; whether a link is on
main is looked up from those. What the store holds is unchanged.
