---
type: feature
tickets: [NXS-641]
facade: none
---
A person can accept or decline a proposal, and edit a rule, from manufakt.io (RFC 0013, "The browser package").

## Problem
The browser package showed the factory's rules and the proposals to change them, but a person on manufakt.io could not act on them: accepting, declining and editing needed `nxs` on another device.

## Use
`engine.factoryAccept(spaceId, key)` merges an open proposal into its rule and answers the accepted proposal; it rejects with `conflict`, naming the blocks, when the rule changed in the same place since the proposal was written, and changes nothing. `engine.factoryDecline(spaceId, key, why)` declines one with a reason. `engine.factoryEdit(spaceId, target, markdown, why)` writes the whole new Markdown of a part, GENESIS or a role, with its change record, and answers the part with its new text, so an editor that saves on demand needs nothing else. Each runs the same checks as its `nxs factory` command on the person's device the browser is, and rejects with `invalid`, `not-open`, `not-found` or `not-allowed` where the command refuses.
