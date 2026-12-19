---
type: feature
tickets: [NXS-572]
facade: breaking
---
The browser package gives the recovery code of the account a browser database created, `engine.recoveryCode()`, and says which opener reopens which database.

## Problem
When manufakt.io's connect page creates a person's account in the browser (RFC 0012, "When the browser creates the account"), the page has to show the account's recovery code after the run, as it does for an account it creates today. The package had no call that gave it, and did not say whether a database `openPersistent` made may be reopened with `openForPairing`, or which database `pairThroughRelay` works on.

## Use
On a database `openPersistent(name)` opened under a new name, which created the account with its account space only, `const code = await engine.recoveryCode()` resolves with the code until the person confirmed it, and with `null` after; a database `openForPairing` opened resolves with `null`. `code.words` are the twelve words to show, and `code.challenge` the two positions, counted from 1, whose words the person types back: `await code.confirm([word, word])` forgets the code once both match, and rejects with `invalid` when a word does not, keeping the code so the page can ask again. The engine holds the code until `engine.close()`; after it, `code.words` is empty and `confirm` rejects with `other`.

Reopen a database with the opener that made it: `openPersistent(name)` reopens the account the browser created, and `openForPairing(name)` a pairing database, paired or still waiting. `pairThroughRelay` works on the account's own database, the one `openPersistent` opens. One `sync({ relayUrl, relayToken })` without `spaceId` on that database, which holds only its account space, resolves once it is connected; afterwards another device pairs into the account through the relay.

Library embedders read the code with `Engine::recovery_code`, which returns a `RecoveryCode` with `words`, `challenge` and `confirm`. Its failures are the new `Error::Recovery`, so an exhaustive match on `Error` needs the new arm.
