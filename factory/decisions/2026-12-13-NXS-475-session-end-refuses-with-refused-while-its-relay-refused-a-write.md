# 2026-12-13 · NXS-475 · session end refuses with `refused` while its relay refused a write

- Decided by: coder on NXS-475
- Why: NoCentralDB 0.5.0-beta.2 stops counting a refused change as unconfirmed (NOC-949), so `nxs session end` deleted writes that exist only in the session's database. Before it deletes anything, `end` reads `Db::sync().current().refused` and `SpaceStatus::refused` of every space the database holds a copy of, the spaces it left included. NoCentralDB's sync status counts a refused change as not unconfirmed today, and whether it will is open (NOC-951), so the wait for confirmation also ends at the first refused change, and the refusal holds under either answer. Any refused change keeps the database and keys and fails with `SessionError::Refused`: the error kind `refused`, as for a sync the relay refused, and a message that names each space, its refused changes and the relay's first code.
- Instead of: `conflict`, the kind of the other refusals of `end`, which an agent could not tell from a timed-out wait; or checking only the open spaces, as `nxs sync` does, which misses the ad-hoc space and the spaces the session just left.
- Topics: sessions, sync, errors
