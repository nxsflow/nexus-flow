---
type: fix
tickets: [NXS-701]
introduced: 0.703.0-beta.2
facade: none
---
On a new device, `nxs sync` now waits for the project's space to arrive, instead of answering `conflict` after two quiet seconds.

## Symptom
On a new machine, in a checkout whose `nexus-flow.toml` names a space of the person's account, `nxs sync` paired the machine into that account and then failed with `conflict`: "that account does not hold the project's space that nexus-flow.toml names".

## When
The project's space reached the new device more than two seconds after any other space: the device that paired it did not hold the space yet, and the device of the account that holds it had not synced since.

## Cause
The check took the account's spaces as complete once their list stayed the same for two seconds, and a space added after that was missed.

## Fix
While it waits, the setup says that another device of the account has to add this machine to the project's space, and to run `nxs sync` on a device of the account that has the project, or open manufakt.io on it. It catches up until the space is there. When `[sync] account` names the account the machine joined, it waits up to 10 minutes and then ends in `timeout` with the same advice. Otherwise it waits up to 30 seconds and then ends in `conflict`, whose text names both reasons: the account does not hold the space, or no device of it has added this machine yet. In every case the space id in `nexus-flow.toml` is kept, and running `nxs sync` again once the space was added finishes the set-up without pairing anew.
