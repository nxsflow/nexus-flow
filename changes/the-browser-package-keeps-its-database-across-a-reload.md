---
type: feature
tickets: [NXS-522]
facade: breaking
---
The browser package opens a member database that survives a reload: `openPersistent(name)` keeps it on OPFS with its keys in IndexedDB, so manufakt.io's page reopens the paired member without a new pairing.

## Problem
`openInMemory()` was the only open in `@nexus-flow/browser`. The device identity and the database lived only as long as the worker, so after every reload the person had to pair the browser again with `nxs member add`.

## Use
In a Dedicated Worker, `await openPersistent("my-app")` opens the database `my-app`, or creates it with a fresh member the first time. After a reload the same name opens the same member, with the spaces and tickets it holds, and `spaces()` tells the page what to sync and show. A name is 1 to 64 of `a`-`z`, `0`-`9`, `-` and `_`. The database opens in one tab of the origin at a time. A failed open rejects with a `kind` the page can show: `storage-failed` while another tab holds the database (or its storage failed), `storage-unavailable` in a browser without OPFS, such as a private window of Firefox or Safari, and `storage-lost` when the browser dropped the files but kept the keys, in which case the person pairs the device again under a new name. Nothing falls back to memory. `openInMemory()` is unchanged. Library embedders open the same database with `Engine::open_browser` on wasm32. A storage failure is now `InitError::Storage` with a `StorageReason`, where it was `InitError::Database` before, so an exhaustive match on `InitError` needs the new arm.
