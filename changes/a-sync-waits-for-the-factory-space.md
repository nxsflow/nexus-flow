---
type: fix
tickets: [NXS-692]
introduced: 0.703.0-beta.1
facade: none
---
`nxs sync` on a device returns only once it holds the factory space of its repository, so the
`nxs factory` command after it no longer fails with `factory_space_not_held`.

## Symptom
Right after an `nxs sync` that finished without an error, `nxs factory edit`, `show` or
`history` failed with `factory_space_not_held`: "this database does not hold the factory space".
Running it again a moment later worked.

## When
On a second device of the person who made the repository, in the sync that first brought it the
factory space, or the record naming it, when the factory space took longer to arrive than the
repository space.

## Cause
A device's sync waited for the repository space, and the coordination space when
`nexus-flow.toml` names it, but not for the factory space they name.

## Fix
`nxs sync` also waits for the factory space of each space it waits for, when the device is one
of its members, that is when its database lists that space. A device that is no member, such as
another developer's, does not wait for it.
