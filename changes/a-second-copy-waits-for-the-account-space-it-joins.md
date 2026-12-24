---
type: fix
tickets: [NXS-621]
introduced: 0.703.0-alpha.4
---
`nxs sync` on a second copy of a project, and a browser page's sync, no longer fail while the device is still joining the person's account space.

## Symptom
`nxs sync` on a second copy failed with "the space … is of the model …, the lock is of the model …". A browser page's sync could fail with the same message.

## When
The device had just been paired into the person's account, and the relay had named the account's own space to it, but the device did not hold that space's key yet. It happened rarely, depending on timing.

## Cause
While a device joins a space, it cannot tell yet which model the space is of. nexus-flow opened every such space; once the account's own space, which is of another model, arrived, reading it failed.

## Fix
nexus-flow opens only spaces of its own model, and waits while a space is still being joined without opening it. A space it opened that turns out to be of another model is closed instead of failing the sync.
