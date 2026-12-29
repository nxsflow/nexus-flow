---
type: feature
tickets: [NXS-643]
facade: breaking
---
`nexus-flow.toml`'s `[space] coordination` is now a cache of the repository space's coordination record: commands follow the record, and `nxs sync` rewrites the file from it and reports `coordination_file_stale`.

## Problem
A checkout whose `nexus-flow.toml` had no `[space] coordination` line never opened the coordination space, even where the repository space recorded its coordination and the database held it. A pm session that manufakt.io's page had added to the coordination was refused at `nxs needs-owner post` with "nexus-flow.toml names no coordination space" until someone added the line by hand. A file that named another coordination than the record was followed, though the space is the truth.

## Use
- Every command that needs the coordination opens the one the repository space's `spaceCoordination` record names where `nexus-flow.toml` names none or another one. This works on a device and in a session, before any sync has rewritten the file. Where the database does not hold that space yet, the refusal says so.
- `nxs sync` rewrites `[space] coordination` from the record where they disagree, keeping every other byte of the file, and its output gains `coordination_file_stale`: `null` where they agree or there is no record, else `code`, `file` (what the file named, or `null`), `record`, `rewritten` and `hint`. Commit the rewritten file so the team's clones agree.
- The seam: `SyncStatus` gains `coordination_file_stale`, a `CoordinationFileStale` or `None`.
