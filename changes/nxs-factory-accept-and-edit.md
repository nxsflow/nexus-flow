---
type: feature
tickets: [NXS-637]
facade: changed
---
A person can now accept a proposal into the factory space's rules, or change a rule directly, with `nxs factory accept` and `nxs factory edit` (RFC 0013).

## Problem
A proposed change to a rule could be written and declined, but not taken: a rule could not be changed at all once the factory space was created.

## Use
`nxs factory accept <key>` merges an open proposal into its rule on a person's device and records the change in the rule's history. A change made to the rule since the proposal was written is kept; when both change the same block, the accept is refused with `conflict`, names the block and changes nothing, and the proposal stays open to be proposed again. Accepting a `role:<name>` proposal creates or changes the role, and a `retire-role:<name>` proposal retires it. `nxs factory edit config --file config.md --why "…"` writes a person's text directly, with `--file -` for standard input and `--ticket <key>` for the ticket it serves. Library embedders call `Engine::factory_accept` and `factory_edit`.
