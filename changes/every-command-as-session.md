---
type: fix
tickets: [NXS-313]
introduced: cycle
---
Every `nxs` command now runs as the session `NXS_SESSION` names, not only `nxs sync` and `nxs session`.

## Symptom
A cloud session paired as pm, on a machine with no key store, got the `no_key_store` error from `nxs member list`, `nxs ticket list`, `nxs decision list`, `nxs prime`, `nxs request list` and the other commands.

## When
`NXS_SESSION` named a session, and the command was any other than `nxs sync` and `nxs session`, on a machine with no key store.

## Cause
Those commands ignored `NXS_SESSION` and opened the device, which needs the device's keys.

## Fix
Every command runs as the session `NXS_SESSION` names, on its own member, and finds the session's database in the data directory `NXS_DATA_DIR` names. Without `NXS_SESSION`, commands run as the device, as before.
