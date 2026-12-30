---
type: fix
tickets: [NXS-672]
introduced: 0.703.0-beta.1
facade: changed
---
After `nxs sync`'s set-up moved a space into your account, your account's other devices now hold their role in it.

## Symptom
Right after the set-up, `nxs member list` sometimes showed your account's other devices in the moved space without a role, or not at all.

## When
The set-up moved a space that only `nxs init` had written into your account, and the list of your account's devices reached the machine after the moved space had synced.

## Cause
The set-up wrote the other devices' roles once the moved space had synced, without waiting for those devices to be added to it.

## Fix
The set-up waits up to 30 seconds for your account's other devices to be in the moved space, shows that it waits, and then writes their roles. It waits for one other device, not for all of them. If none comes in time, it still ends set up and says that they get their role when they next sync.
