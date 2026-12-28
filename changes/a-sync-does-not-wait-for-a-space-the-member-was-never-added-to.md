---
type: fix
tickets: [NXS-652]
introduced: 0.703.0-alpha.13
facade: breaking
---
`nxs sync` no longer times out on a coordination space the member was never added to. It finishes once the rest is synced and names that space, with what to do.

## Symptom
`nxs sync` of a pm session timed out. Its report listed the coordination space as not held and its initial sync as not complete.

## When
`nexus-flow.toml` named a coordination space, or another space beside the repository space, that the member is not in. For example, pm was paired into the repository before `nxs space create-coordination` or `join-coordination` ran, so nobody added pm to the new space.

## Cause
The sync waited for every space `nexus-flow.toml` names, and a member never added to a space can never hold it.

## Fix
After it has reconnected once, so the relay has named every space the member belongs to, the sync stops waiting for such a space. It finishes as usual and lists the space under `not_added`, each entry as `{ "space": "<id>", "kind": "coordination", "code": "not_added", "hint": "…" }`. The hint asks a person's device that is an admin of that space to add the member. The screen and the markdown show it too. The repository space is still waited for, as before. On the seam, `SyncStatus` gains the field `not_added: Vec<SpaceNotAdded>`, so code that builds a `SyncStatus` with a struct literal must now set it.
