---
type: feature
tickets: [NXS-308]
---
`nxs account identity` prints this device's account identity, and with `--md` the bare 64 hex digits, ready for a relay's allowlist.

## Problem
The account identity came only inside the JSON of other commands, so it could not go into a relay's allowlist (`RELAY_ALLOWED_ACCOUNTS`) without taking off the JSON quotes.

## Use
`nxs account identity` prints `{"account_identity": …}` by default, and with `--md` the 64 lowercase hex digits alone and a newline, so it can go straight into `RELAY_ALLOWED_ACCOUNTS`. A device paired a moment ago prints it before its first sync; a device still waiting to be paired fails with `not_found`. The JSON of `nxs init`, `nxs device pair`, `nxs device join` and `nxs member list` still carries `account_identity`, unchanged. `Engine::account_identity` gives it through the library.
