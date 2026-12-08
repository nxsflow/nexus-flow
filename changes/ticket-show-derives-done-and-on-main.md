---
type: feature
tickets: [NEX-118]
---
`nxs ticket show` derives `done` and `on_main` for the ticket, each work link and each dependency from the repository's local git.

## Problem
`nxs ticket show` did not say whether a ticket's work had reached the base branch.

## Use
`nxs ticket show` prints `done` and `on_main`. A done ticket is on main once a commit on the base branch names its key in its title, a range such as `ka.13..ka.23` included, or when all its work is artifacts. Nothing is fetched; without a checkout the values are `null`.
