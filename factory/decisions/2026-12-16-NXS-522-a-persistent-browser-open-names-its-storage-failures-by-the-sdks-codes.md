# 2026-12-16 · NXS-522 · A persistent browser open names its storage failures by the SDK's codes

- Decided by: coder on NXS-522
- Why: the page must tell three cases apart (no OPFS, the database held by another tab, files the browser dropped), and NoCentralDB names exactly these as `StorageUnavailable`, `StorageFailed` and `StorageLost`. So the store maps each to `InitError::Storage` with a `StorageReason`, wherever the open runs, and the browser package rejects with `storage-unavailable`, `storage-failed` and `storage-lost`. `storage-failed` keeps the SDK's wider meaning (any storage failure, most often another tab), because the SDK does not tell a held pool from a failed one. A name the SDK refuses stays `other`, with the SDK's message.
- Instead of: a kind such as `tab-busy` that claims more than the SDK knows, or folding the three cases into `other` with only the message telling them apart
- Topics: browser, storage
