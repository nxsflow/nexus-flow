---
type: feature
tickets: [NXS-450]
facade: none
---
A done ticket now counts as on main when one of its linked PRs or branches is on main, also when no commit title names its key.

## Problem
A done ticket was on main only when a commit title on the base branch named its key or its v1 id. A ticket whose commits name it by another key, such as one of the tickets the Linear import brings in whose commits say `NEX-n` for `NXS-n`, read done but not on main, and kept blocking every ticket that depends on it, although its merged PR was linked to it.

## Use
Link the PR or branch to the ticket, with `nxs ticket work <key> --pr <url>` or `--branch <name>`, or let the import link it. Once the PR's recorded commit is reachable from the base branch, or the branch's tip is, `nxs ticket show` reports the done ticket as on main, and the tickets that depend on it stop being blocked by it. It reads your local git as before, so `git fetch` the base branch first. In the browser package nothing changes: without a checkout, on main stays unknown.
