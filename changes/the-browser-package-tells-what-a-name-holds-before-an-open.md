---
type: feature
tickets: [NXS-586]
facade: changed
---
The browser package's new `exists(name)` tells what the browser holds under a name, nothing, an account database, or a pairing database that was paired or still waits, without creating or changing anything, so a page chooses its opener before it opens.

## Problem
`openPersistent(name)` creates an account under a name the browser holds nothing under, so a page could not call it to find out whether a database was there. manufakt.io's board and its `/connect` page chose the opener by the name alone. The doc of `openForPairing` also said it always opens a new database, though on a pairing database that exists it reopens it as it is.

## Use
`await exists(name)` resolves with `null`, `"account"`, `"paired"` or `"waiting"` (the TypeScript type `DatabaseKind | null`). On `null`, the name is free: `openPersistent(name)` creates an account there, `openForPairing(name)` a database that waits to be paired. On `"account"`, reopen with `openPersistent(name)`; `openForPairing` refuses it with `not-for-pairing`. On `"paired"` or `"waiting"`, either opener reopens it as it is. Like an open, `exists` rejects with `storage-unavailable` without OPFS and `storage-failed` while another tab holds the storage. Library embedders call `Engine::browser_database(name)` on wasm32, which returns the new `DatabaseKind`.
