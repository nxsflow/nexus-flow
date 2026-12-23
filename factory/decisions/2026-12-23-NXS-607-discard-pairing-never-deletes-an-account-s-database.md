# 2026-12-23 · NXS-607 · discardPairing never deletes a database that is a device of an account

- Decided by: coder on NXS-607
- Why: `discardPairing(engine)` deletes a database with its keys, and a database that is a device of an account (the account's own, or one paired into it) cannot be got back: the device would stay a dead member of every space of the account until the person removed it with the recovery code. So the package checks the engine's account identity first and rejects with `not-allowed` while the engine stays open. Only a database still waiting to be paired is withdrawn, closed and deleted. A page's `PairingRequest` reaches the request only weakly, as `recoveryCode()`'s object does (NXS-572), so the engine can drop it and give the database back before the SDK's delete, which refuses a database the worker still holds open.
- Instead of: deleting whatever database the engine holds, which loses a paired device to a page's mistake; leaving the page's request object a strong handle, which keeps the database open and makes the delete fail.
- Topics: browser, pairing, storage
