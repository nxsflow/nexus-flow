---
type: fix
tickets: [NXS-670]
introduced: 0.703.0-beta.1
facade: changed
---
`nxs sync` no longer replaces the space id a committed `nexus-flow.toml` names with a new, empty space when the computer never held that space.

## Symptom
In a clone of a project whose committed `nexus-flow.toml` names the project's space, on a computer that never held it, `nxs init` answered "already in nexus-flow.toml". A later `nxs sync` then reported "Space … moved into your account" and told you to commit `nexus-flow.toml`. Nothing had moved. nxs had created a new, empty space in the signed-in account and written its id into the file. Committing that file points every checkout of the project at the empty space. The project's space and its tickets were not touched.

## When
`nxs sync` setting up sync on a computer where `nxs init` ran in such a clone, while signed in to an account.

## Cause
The move of a space into your account counted a computer whose own account held no space at all as one whose spaces nobody else had seen. It created the space again even though this computer had never held the space `nexus-flow.toml` names.

## Fix
A space now moves into your account only when this computer created it with `nxs init` and nobody else has seen it. Any other id in `nexus-flow.toml` is kept.
- If the account you join holds the project's space, the computer syncs that space.
- If the account does not hold it, `nxs sync` stops with `conflict` and keeps the space id in `nexus-flow.toml`. This holds whether the computer joined an account or created one. The message says to sign in with the account that holds the space, or to ask for the space to be shared with yours.

`nxs init` in such a clone now says that this computer does not hold the space yet and that `nxs sync` gets it. Its JSON carries `held: false`. Do not commit a `nexus-flow.toml` that an earlier `nxs sync` rewrote this way; restore the committed one with `git checkout nexus-flow.toml`.
