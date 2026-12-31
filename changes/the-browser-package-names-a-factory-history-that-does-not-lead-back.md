---
type: fix
tickets: [NXS-693]
introduced: 0.704.0-alpha.2
facade: none
---
The browser package now rejects with `factory-history-broken` and its code when a version of a rule cannot be rebuilt from its changes, as `nxs` names it.

## Symptom
`factoryPart` with `at`, `factoryHistory` and `factoryAccept` rejected with `kind` `other` and no code when a part's history did not lead back to the version needed, so a page could not tell it apart from a database failure.

## When
A part was edited without a change record, for example by a write past the factory's own commands, and a page read an earlier version of it or accepted a proposal written against one.

## Cause
The browser package passed the store's `factory_history_broken` refusal on as an unknown failure.

## Fix
These calls reject with `kind` `factory-history-broken` and `code` `factory_history_broken`, and the message names the part and the version.
