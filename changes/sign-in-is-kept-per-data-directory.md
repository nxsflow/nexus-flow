---
type: fix
tickets: [NXS-583]
introduced: 0.701.0-beta.1
facade: none
---
A second data directory signed in to manufakt.io no longer takes over the sign-in of the machine's
main data directory: each data directory keeps its own refresh token in the key store.

## Symptom
After `nxs sign-in` in a second data directory (`NXS_DATA_DIR`), the main data directory synced as
the second one's account, and `nxs sign-out` in either signed both out.

## When
Two data directories on one machine signed in to the same stage, such as a test account beside the
person's own.

## Cause
The key store item that holds the sign-in's refresh token was named by the stage alone (service
`nexus-flow`, account `manufaktio-<stage>`), so every data directory read and wrote the same item.

## Fix
The item is now named by the stage and the data directory. The platform's default data directory
keeps the name `manufaktio-<stage>`, so a machine signed in before stays signed in. Any other data
directory uses `manufaktio-<stage>-<hash>`, from its canonical path, and `nxs sign-out` names that
item when it asks the person to remove it. A second data directory signed in before this release
holds no item of its own yet: run `nxs sign-in` there again.
