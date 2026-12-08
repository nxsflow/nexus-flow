---
type: feature
tickets: [NXS-184]
---
The move from v1 carries a repository's `factory/decisions/` into its space.

## Problem
A repository's decision files in `factory/decisions/` stayed behind when it moved from v1; its space held none of them.

## Use
Run the move from v1: each file merged on the base branch becomes one decision, older first, with its topics, tickets and supersessions, and a second run moves only the files merged since. A `Supersedes:` line that names a file the folder does not hold stays in the decision's text and is reported as `unresolved_supersedes`.
