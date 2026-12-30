---
type: feature
tickets: [NXS-639]
facade: changed
---
`nxs factory import` also imports `factory/decisions/*.md` into the decision log.

## Problem
The import moved the texts and roles, but the decision files stayed in git, so the decision log in the space didn't hold the team's decisions.

## Use
`nxs factory import` writes each decision file of the base commit as `nxs migrate` maps it: its name is the handle, the heading gives the date, ticket part and title, and each `Supersedes:` name becomes a supersession. Superseded files are written first. A decision whose handle the space already holds is `unchanged`, so a second import, or one after `nxs migrate`, writes nothing twice. `--skip decisions/<name>.md` skips one.

A file RFC 0003 wouldn't take refuses the whole import with `factory_import_refused`, naming each file and rule; no text or decision is written.

`--check` counts the decision files too, and names each one the space doesn't hold as a difference.
