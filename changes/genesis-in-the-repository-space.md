---
type: feature
tickets: [NXS-426]
facade: breaking
---
`nxs genesis copy` and every `nxs sync` now write the base branch's `factory/GENESIS.md` into the repository space as rich text, so manufakt.io can show it beside the repository's tickets and decisions.

## Problem
A repository's GENESIS lived only in git. manufakt.io reads what a member's database holds of the repository space, without a checkout, so it could show the tickets and decisions but not the product description they serve.

## Use
Run `nxs sync` as before, or `nxs genesis copy` on its own. Once nothing is behind, the step takes `factory/GENESIS.md` from the base branch as the last `git fetch` brought it (`origin/main`, never the working tree or a commit nobody pushed) and writes it into the space: the whole file the first time, and from then on only the blocks each change touches, merged with any edit made in the space. Only the repository's pm writes it, or the owner's devices where the repository has no pm; every other member reports `not_writer`. A GENESIS with an image, or with the `<!-- nexus-flow: owner-rules -->` mark until NoCentralDB can write it (NOC-902), is `unsupported` and not written. `nxs genesis copy` prints `{"space": "written", "path": "factory/GENESIS.md", "genesis": {"commit": …, "committed_at": …, "subject": …, "base": "main", "copied_at": …, "author": …}}`, and `nxs sync` the same under `genesis`, `null` with a warning on stderr when the step failed, which fails no sync. On the seam, `Engine::genesis()` reads GENESIS from the local copy, with or without a checkout, and `Engine::genesis_copy()` runs the step; `Engine::sync` runs it too and returns it in the new field `SyncStatus::genesis`, and `Error` has the new variant `GenesisText`, which an exhaustive `match` must now handle.
