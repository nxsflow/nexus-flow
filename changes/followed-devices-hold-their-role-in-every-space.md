---
type: fix
tickets: [NXS-552]
introduced: 0.702.0-beta.1
facade: none
---
A further device of your account now holds your account's role in every space it reaches, also in
a repository you set up after it joined and in a space your first device held without having it
open when it paired.

## Symptom
`nxs member list` showed the account's other device without a role in such a space, and the device
was not treated as `owner` there: for example it did not write the repository's origin, and a
second copy on it could not merge into that space.

## When
You ran `nxs init` in a further repository after pairing a second device, or paired a device from
one checkout while your first device held spaces of other repositories.

## Cause
NoCentralDB adds the account's devices to every space, but nexus-flow wrote their role records only
in the spaces the pairing command had open.

## Fix
The device that creates a space, or pairs a device, writes the other devices' records right away,
with its own role, in every space of the account it holds.
