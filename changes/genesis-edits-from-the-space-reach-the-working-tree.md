---
type: feature
tickets: [NXS-426]
facade: breaking
---
An edit made to GENESIS in the repository space, such as in manufakt.io once it can edit, now reaches the working tree's `factory/GENESIS.md` with the next `nxs sync` or `nxs genesis copy`, and the output says so.

## Problem
GENESIS in the space could be edited, but the edit stayed there: no checkout saw it, and the base branch, where the merge gate reads the rules, never would.

## Use
Run `nxs sync` or `nxs genesis copy` as before. Each block the space changed is written into the working tree's `factory/GENESIS.md` where the working tree still holds that block as the base branch has it; every other byte keeps its form, and nothing is staged or committed, so the edit reaches the base branch only through a pull request, which CODEOWNERS sends to the owner. A block the working tree changed too is left as it is. The report gains `file`: `written`, `current`, `local_changes` or `skipped` (when this member's git is behind, or the space holds no GENESIS), and `--md` adds the line `- factory/GENESIS.md: edits from the space written into the working tree`, so an agent is not surprised by a change it did not make. On the seam, `GenesisCopied` has the new field `file`, a `GenesisFile`.
