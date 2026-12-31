---
type: feature
tickets: [NXS-682]
facade: none
---
The report of `nxs migrate --from-linear` no longer lists done tickets that commits name only by their old key, since they now read as on main.

## Problem
The report listed a done ticket whose commits on the base branch name it only by its team's old key, such as `NEX-12` for `NXS-12`, as `named_only_by_old_key`, for you to look at because it would read done and not on main. Since a done ticket also counts as on main when one of its linked PRs or branches is, each of those tickets reads as on main after the import: it is linked from the very commit that names it.

## Use
Run `nxs migrate --from-linear` as before. The report has no entry of kind `named_only_by_old_key` any more, in its text or in its JSON; a script that reads that kind finds none. Such a ticket is linked to the PR of the commit that names it, or, without GitHub or a PR number, to the base branch, and `nxs ticket show` reports it as on main.
