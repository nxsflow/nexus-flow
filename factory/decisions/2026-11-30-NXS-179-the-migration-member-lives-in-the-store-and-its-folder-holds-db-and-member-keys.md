# 2026-11-30 · NXS-179 · The migration member lives in the store, and its folder holds db/ and member.keys

- Decided by: coder on NXS-179
- Why: creating, pairing, adding and removing a member are NoCentralDB calls, and only `nexus-flow-store` depends on the SDK (RFC 0001), so the member is `store::migration::member`, beside the move's write path, and `nexus-flow-migrate` reaches it through the store once the replay needs it. `<data dir>/migration/<run>/` holds `db/` and `member.keys`, the names a session's folder uses, and no `agent` mark, since a migration member is always an agent. The device checks that it is an admin of the repository space before the folder is created, so `not_admin` leaves nothing behind, and a failure after it deletes the folder again.
- Instead of: `crates/migrate/src/member.rs`, which would need the SDK in a second crate; or letting `members::add` refuse a non-admin after the member's database was created and paired.
- Topics: migration, members, storage, v2
