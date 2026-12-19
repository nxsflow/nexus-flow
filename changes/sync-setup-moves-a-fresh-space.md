---
type: feature
tickets: [NXS-538]
facade: changed
---
`nxs sync` now moves a repository space nobody else has seen into your manufakt.io account, where
before it refused, and tells manufakt.io's connect page whether it can (`own=fresh` or `own=kept`).

## Problem
On a machine where `nxs init` created a repository space before any sign-in, the device held an
account of its own. When your manufakt.io account turned out to live on another device, `nxs sync`
stopped with `conflict` and asked you to run `nxs device join --request --leave-account` by hand.
That happened on every second machine, and on the first one once the browser had created your account.

## Use
Run `nxs sync` as before. If the repository space is the only space on this device, no other member
has it, this device has never synced, and it holds only what `nxs init` wrote, the setup pairs this
machine into your account beside the old one. It then creates the space again under your account and
prints `✓ Space <name> moved into your account`. The new id is written into `nexus-flow.toml`:
commit that file. `setup.rehomed` in the JSON output lists `{old, new}` for the space. The old
database stays on the device, untouched. A space that holds more still ends in `conflict`, and the
message says what to run instead. For embedders, the facade adds `Engine::device_own_with`,
`Engine::device_move_space_with`, `Own` and `MovedSpace`.
