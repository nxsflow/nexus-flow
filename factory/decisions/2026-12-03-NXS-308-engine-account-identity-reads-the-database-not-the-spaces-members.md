# 2026-12-03 · NXS-308 · `Engine::account_identity` reads the database's account, not the space's members

- Decided by: coder on NXS-308
- Why: the identity belongs to the member's database (`db.account().identity()`), and a device paired a moment ago has it before its copy of the repository space lists any member of its account, so picking it from `Engine::members` failed for that device.
- Instead of: reading the first `account_identity` from `Engine::members`, which adds no seam symbol but finds none until the device has synced.
- Topics: members, relay, seam
