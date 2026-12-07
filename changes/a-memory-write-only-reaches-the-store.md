---
type: feature
tickets: [6j6v.g0ye]
facade: breaking
---
Saving a memory no longer touches `NEXUS_MEMORY.md` in a repository with an `origin`, so it never dirties a checkout; the file now reaches the repository through its own pull request.

## Problem
Every memory write regenerated `NEXUS_MEMORY.md` in the working copy, which dirtied the tree of whatever job held the checkout.

## Use
The background service publishes the file at most once a day when something changed, and the new `nxm doc --publish` does the same on demand. Both build the commit without touching any checkout, and need `gh` plus push rights. A checkout's copy can therefore lag the store by a while; `nxm prime` and `nxm recall` read the store and win.

`nxm doc --check` now fails only on a hand edit, or on a file that should be there and is not, and reports a copy that is merely behind as a note with exit 0. After this update, each such repository on your machine that holds memories gets a first publish pull request; one with an empty store and no file on its default branch gets none. A failed publish never fails a memory write: it is retried hourly and its reason stands in `nxm doc --check` and `nxs sync daemon status`. A workspace with no `origin` keeps writing the file directly. If an older `nxm` left the file modified and uncommitted, `nxm doc --check` reports it as a hand edit until you run `git restore NEXUS_MEMORY.md`.

For a host embedding `nexus-memory`: `Engine::doc_publish`, `doc_publish_with` and `doc_publish_record` are new, a write through the handle no longer writes the file where there is an `origin`, and the exhaustive enums `project_doc::Drift` and `project_doc::Skip` gain `Pending` and `PublishedSeparately`, so a `match` over them needs an arm.
