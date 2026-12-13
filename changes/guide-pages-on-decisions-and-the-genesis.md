---
type: feature
tickets: [NXS-468]
---
The docs on nxsflow.com have a page on decisions and a page on the genesis for v2's `nxs`, in English and German.

## Problem
How to record a decision, read the rules in force, and supersede or withdraw a decision, and how `factory/GENESIS.md` is created, guarded and copied into the space, was only in `--help` and the RFCs.

## Use
Open the docs on nxsflow.com: the decisions page records a decision with `nxs decision add`, reads it with `nxs decision list` and `nxs decision show`, supersedes and withdraws it, and shows when it is on main; the genesis page creates `factory/GENESIS.md` with `nxs genesis create`, explains the rules on what comes back to the owner, and copies it into the space with `nxs genesis copy`. Every command on the pages is run against `nxs` in a test, so the output shown is what `nxs` prints.
