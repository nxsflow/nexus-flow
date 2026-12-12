---
type: feature
tickets: [NXS-439]
facade: none
---
A GENESIS with the `<!-- nexus-flow: owner-rules -->` mark is copied into the repository space, and the mark comes back exactly.

## Problem
`nxs genesis copy` and `nxs sync` reported `space: unsupported` for a GENESIS with the mark of the rules on what comes back to the owner, and wrote nothing into the space, so manufakt.io showed no GENESIS for such a repository.

## Use
Run `nxs sync` or `nxs genesis copy` as before. The mark is held in the space as a node of its own, and `Engine::genesis` and every edit made in the space that reaches `factory/GENESIS.md` give it back as the line `<!-- nexus-flow: owner-rules -->`, so the rules the merge gate reads stay the same. A GENESIS with an image or other HTML is still `unsupported`.
