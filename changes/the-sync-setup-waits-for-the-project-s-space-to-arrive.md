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
The setup says it waits for the account to add the machine to the project's space, and catches up until that space is there. When `[sync] account` names the account the machine joined, it waits up to 10 minutes and then ends in `timeout`, telling the person to sync a device that holds the space and run `nxs sync` again. Otherwise it waits up to 30 seconds and then ends in `conflict` as before, with the space id in `nexus-flow.toml` kept.
