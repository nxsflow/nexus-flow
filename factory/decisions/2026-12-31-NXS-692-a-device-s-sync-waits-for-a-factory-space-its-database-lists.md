# 2026-12-31 · NXS-692 · A device's sync waits for a factory space its database lists

- Decided by: pm, on the coder's proposal
- Why: a second device's `nxs sync` could return before it held the factory space the repository space names, and the `nxs factory` command after it failed with `factory_space_not_held`. A sync now also waits for the factory space of each space it waits for, but only while the database lists that space, held or being joined. The relay's welcome lists every space of the member, so a member that isn't in the factory space, or a repository from before factory spaces, finishes as fast as before, and `nxs sync --json` names no factory space in `not_added`.
- Left open: a factory space created while a device of the account is connected, whose record reaches the device before the notice that it joined, is not waited for in that one sync.
- Instead of: waiting for a factory space the database does not list too, which closes that window but costs every non-member a 2 s reconnect on each sync.
- Topics: sync, factory
