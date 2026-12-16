# 2026-12-16 · NXS-536 · The setup syncs once before it sends the browser to wait for the account

- Decided by: coder on NXS-536
- Why: with `join=browser` the page waits for an answer from the account at the relay, which serves an account's mailbox only once a device of it has synced there; on a first machine nothing has, so `nxs` syncs once after leg 1, as `nxs sync` would, before it answers the callback with the 303 to `step=pair`, and the first sync of RFC 0012's flow starts there.
- Instead of: answering the callback first and syncing while the page waits, which lets the page's `waitForPairing` meet `UnknownMailbox` on every first machine.
- Topics: sync, pairing, rfc
