---
type: feature
tickets: [NXS-522]
facade: changed
---
The browser package's engine lists the spaces it holds, each with the relay it syncs through, so a page knows which spaces to sync and show.

## Problem
A page that loaded `@nexus-flow/browser` could read only the space it named in `sync`. It could not ask the engine which spaces its member had been added to.

## Use
`await engine.spaces()` answers `[{ spaceId, relayUrl }]`, in the order of the space ids. It lists the spaces of nexus-flow's model the member belongs to, without the member's own account space, a space it is still joining, or one it was removed from. `relayUrl` is the relay URL the page last gave `sync`, without the token, or `null` before a sync. A closed engine rejects with `kind: "other"`. Library embedders get the same list through `Engine::spaces`.
