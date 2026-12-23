---
type: feature
tickets: [NXS-605]
facade: changed
---
`nxs sync` gives a checkout its space by itself: once the device is in your account, it joins your account's space of the repository's origin, or creates the space there, so `nxs init` is no longer a step of setting up sync. A second copy of the project merges into your account's space without asking first.

## Problem
Before you could set up sync for a repository, you ran `nxs init`, which created the space in this device's own account before nxs could know whether your account already had one. On a second computer that left a copy of the project, which the setup then moved or merged, and the merge asked before it copied anything, which needed a terminal. In a checkout without `nexus-flow.toml`, every command, `nxs sync` included, failed with `no_workspace`.

## Use
Run `nxs sync` at the root of the checkout. With nothing set up, it runs the setup; once the device is in your account it looks for your account's space of the repository's `origin` remote. With one, it prints `✓ Joined your account's space <org>/<repo>`; with none, `✓ Created the space <org>/<repo> in your account`; either way it writes `nexus-flow.toml` with the space, the stage and the account, and says to commit it. When your account has two or more spaces of that origin, it shows them in a menu, which needs a terminal (`terminal_required` without one). When only a teammate's space matches, it stops with `conflict` and creates nothing: pull the `nexus-flow.toml` they committed. The same happens on every later `nxs sync` in a checkout whose `nexus-flow.toml` names no space; the JSON then holds `setup` with `space` alone, `{"id": "<space id>", "how": "found"}` or `"created"`, and the whole setup's `setup` carries `space` too. A copy that `nxs init` made earlier is merged at once and the terminal reports what it copied and that the copy stays on the machine as it was; `nxs sync --stage <stage>` merges it without a terminal. `nxs init` still works, for island mode and for a space before any network. Library embedders get `Engine::open_device_with`, `Engine::device_find_space_with`, `Engine::device_join_space_with` and `repository_space`.
