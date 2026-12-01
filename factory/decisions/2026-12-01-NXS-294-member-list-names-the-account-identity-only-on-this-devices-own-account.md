# 2026-12-01 · NXS-294 · `nxs member list` names `account_identity` only on the rows of this device's own account

- Decided by: coder on NXS-294
- Why: NoCentralDB tells a database only its own account's identity (`db.account().identity()`); a member's certificate gives its account's fingerprint, which cannot be turned back into the identity, and its key record is not an interface. So every row carries `account_identity`, the identity on a member of this device's account and `null` on another's, which keeps the list an array and the field additive.
- Instead of: a top-level `account_identity` beside the rows, which would turn the list from an array into an object and break every reader of it.
- Topics: members, output, relay
