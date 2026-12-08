---
type: feature
tickets: [NXS-185]
---
A ticket moved from v1 is on main once a commit on the base branch names its v1 id in its title, and the move resolves each closed v1 item.

## Problem
Commits made under v1 name a ticket by its v1 id, not by its v2 key, so a moved ticket could not be on main through them, and a closed v1 item needed a state in v2.

## Use
A commit on the base branch that names a ticket's v1 id, such as `6j6v.pzkb`, in its title puts the ticket on main, as its key does. The move resolves each closed v1 item: `done`, with a work link for each base-branch commit that names its v1 id (a merged pull request on GitHub for a `(#12)` title, otherwise the base branch), or `canceled` with its closing comment kept.
