---
type: fix
tickets: [NXS-652]
introduced: 0.703.0-alpha.13
facade: breaking
---
`nxs sync` no longer times out on a coordination space the member was never added to. It finishes once the rest is synced and names that space, with what to do. `nxs member add` now adds a pm that is already in the repository space to the spaces it is missing from.

## Symptom
`nxs sync` of a pm session timed out. Its report listed the coordination space as not held and its initial sync as not complete.

## When
`nexus-flow.toml` named a coordination space, or another space beside the repository space, that the member is not in. For example, pm was paired into the repository before `nxs space create-coordination` or `join-coordination` ran, so nobody added pm to the new space.

## Cause
The sync waited for every space `nexus-flow.toml` names, and a member never added to a space can never hold it. `nxs space create-coordination` and `join-coordination` add none of the repository's agents, and `nxs member add` refused a pm that was already in the repository space, so there was no way to add it.

## Fix
After it has reconnected once, so the relay has named every space the member belongs to, the sync stops waiting for such a space. It finishes as usual and lists the space under `not_added`, each entry as `{ "space": "<id>", "kind": "coordination", "code": "not_added", "hint": "…" }`. The hint names the command that adds the member. The screen and the markdown show it too.

A person's device that is an admin of the coordination space adds pm there with `nxs member add <invitation> --role pm`, using the invitation that `nxs session invitation` prints on pm's side. If pm is already in the repository space with the role `pm`, it is added to the coordination space as a writer and to that space's factory space as a reader. It keeps its tag, and no space gets a second record of it. A member with another role is still refused with `conflict`. The repository space is still waited for, as before. On the seam, `Engine::member_add` adds such a member in the same way, and `SyncStatus` gains the field `not_added: Vec<SpaceNotAdded>`, so code that builds a `SyncStatus` with a struct literal must now set it.
