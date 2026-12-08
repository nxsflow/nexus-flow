---
type: feature
tickets: [NXS-290]
---
`nxs init` recognises a repository that used v1 even when its checkout has no `.nxs/`, as in a fresh clone or a cloud session.

## Problem
`nxs init` saw v1 only through `.nxs/`, so a fresh clone or a cloud session of a repository that used v1 looked like a repository v1 never touched, and nothing pointed to `nxs migrate`.

## Use
`nxs init` lists, as `v1_markers`, the files only v1 writes into the tree: `NEXUS_MEMORY.md` with v1's generated header, `.nxs-personas/`, and v1's managed block in `AGENTS.md` or `CLAUDE.md`. `v1_workspace` still says only whether `.nxs/` is there. With `--md`, a checkout with markers but no `.nxs/` is told to run `nxs migrate` where `.nxs/` is.
