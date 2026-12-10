---
type: feature
tickets: [NXS-294]
---
`nxs init`, `nxs device pair`, `nxs device join` and `nxs member list` print `account_identity`, the identity a NoCentralDB relay's allowlist admits the account by.

## Problem
A team that wanted to deploy a relay of its own had no command that named the account identity its allowlist (`RELAY_ALLOWED_ACCOUNTS`) needs.

## Use
`account_identity` is the account's identity, 64 lowercase hex digits. The first device of an account reads it from `nxs init`. It is `null` while a device waits to be paired, and on `nxs member list` it is given only on the rows of this device's own account, `null` on another's. `init_with`, `Engine::device_pair`, `Engine::device_join_complete` and `Engine::members` report it through the library.
