---
type: feature
tickets: [NXS-641]
facade: changed
---
The browser package reads the rules of a space's factory, its goals and its decisions, a ticket shows the goals it serves, and `onChange` says what changed (RFC 0013, "The browser package").

## Problem
manufakt.io could show a space's tickets but none of its rules: not the factory's texts, GENESIS or the roles, nor their history or the proposals to change them, nor the goals and decisions. And `onChange` only said that a space changed, so a page had to re-read everything after each sync.

## Use
`engine.factoryParts(spaceId)` lists every part of the space's factory, retired roles included, each with its version, its last change, who made it and why, and its open proposals; `engine.factoryPart(spaceId, target, at?)` gives one with its Markdown, as it stands or at an earlier version; `engine.factoryHistory(spaceId, target)` its changes, newest first; `engine.factoryProposals(spaceId, status?)` the proposals, newest first, each marked `stale` when the rule moved on since it was written; and `engine.factoryProposal(spaceId, key)` one with its text and diff. `engine.goals(spaceId)` and `engine.goal(spaceId, key)` read a coordination space's goals, in focus first; `engine.decisions(spaceId, filter?)` gives the decisions' index as `nxs decision list` does, filtered by `{ current, ticket, topic, since }`, and `engine.decision(spaceId, handle)` one in full. Each ticket of `tickets(spaceId)` now carries `goals`, the goals it serves with their key, title and status. `spaceId` is the repository or coordination space the page opened; a page never names a factory space, and `spaces()` lists those with `kind: "factory"`. `onChange((spaceId, changed) => …)` now passes what changed, any of `"tickets"`, `"goals"`, `"decisions"`, `"factory"` and `"proposals"`, a change in the factory space under the space it belongs to; a listener that takes only `spaceId` keeps working, and is now also called for changes that touched no ticket. `installState` is `null` until the shipped defaults live in the space, and a goal's `consumer`, `contributors`, `movedTo` and `movedFrom` read `null` or empty until goals move between spaces. Library embedders call `Engine::factory_parts_with_retired`, and `FactoryPart` gains `retired`, `changed_why`, `changed_source` and `proposals`.
