---
type: breaking
tickets: [NXS-554]
facade: breaking
---
`nxs sync` now merges a second copy of a project into the space your manufakt.io account already
holds for it, where before it stopped with `conflict`. A fresh copy uses that space instead of
creating a second one.

## Problem
You ran `nxs init` on a second computer before it was in your account and made tickets there. That
computer then held a space of its own for the project. `nxs sync` refused to move it and asked you
to pair by hand, and the project ended up with two spaces. A copy that held only what `nxs init`
wrote was created again under your account, beside the space the project already had.

## Use
Run `nxs sync`. If the copy is this device's only space, has no other member, was not moved from v1
and has a git `origin`, the setup pairs the machine into your account beside the old database. It
syncs your account's spaces and finds the one with the same origin; with two, it shows a menu. Then
it asks once, before anything is written:

```
  Your account already has the space nxsflow/nexus-flow.
  This copy holds 2 tickets, 0 decisions and 1 note of its own.
? Merge this copy into nxsflow/nexus-flow? [Y/n]
✓ This copy merged into nxsflow/nexus-flow: 2 tickets, 0 decisions, 1 note
```

Tickets keep their keys. Links, notes and authors are carried over, and `nexus-flow.toml` names your
account's space afterwards: commit it. `setup.merged` in the JSON output lists
`{old, into, tickets, decisions, notes, shared_keys}`. `n` or Esc ends the setup with exit 130 and
nothing moved. The next `nxs sync` in a terminal asks again; without a terminal it stops with
`terminal_required`. A merge that stopped half way is carried on by the next `nxs sync`, and until
then other commands stop with `conflict` and say to run it. The old database stays on the device,
untouched.

## Migration
Nothing to do by hand. For embedders, the facade adds `Error::Merge` and `InitError::MergeUnfinished`.
A `match` that lists every variant of either needs an arm for the new one. It also adds
`Engine::device_may_merge_with`, `Engine::device_catch_up`, `Engine::device_merge_candidates_with`,
`Engine::device_merge_plan_with`, `Engine::device_merge_with`,
`Engine::device_merge_unfinished_with`, `Engine::device_merge_waiting_with` and
`Engine::device_use_space_with`, with `MergeCandidate`, `MergePlan`, `Merged` and `MergeError`.
