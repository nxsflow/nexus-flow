---
type: fix
tickets: [NXS-647]
introduced: 0.703.0-alpha.13
facade: changed
---
A device of your account that joined a space without a role or a ticket tag gets both on its next
`nxs sync`, so `nxs ticket create` works there again.

## Symptom
On a device that joined the account, `nxs member list` showed the device without a role and
without a tag in the repository space, and `nxs ticket create` failed with `no_tag`.

## When
The browser paired the device (`join=nxs`), and the setup of `nxs sync` stopped after the pairing,
or the device reached the space only after the setup's step that writes its own records. A device
given a tag with `nxs member retag` instead still had no role.

## Cause
A device wrote its own role record only once, in that one step of the setup, and no later
`nxs sync` wrote it.

## Fix
Every `nxs sync` on a device writes its own record in each space that holds none of it, with the
role another device of the account holds there and a free tag, and gives a record that holds only
a tag that role, keeping the tag.
