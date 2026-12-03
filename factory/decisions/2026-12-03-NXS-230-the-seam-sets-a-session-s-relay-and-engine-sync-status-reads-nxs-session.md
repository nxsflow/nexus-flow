# 2026-12-03 · NXS-230 · The seam sets a session's relay, and Engine::sync_status reads NXS_SESSION

- Decided by: coder on NXS-230
- Why: the seam's functions that read the environment run as the member `NXS_SESSION` selects, and the ones that take `Options` act for the device (NEX-98). The seam gains `set_session_relay(&options, &session, &relay)`, the counterpart of `Engine::as_session` for the relay, and `set_relay_from_env(&relay)`, which sets the relay of the member `Engine::open` would open; `set_relay(&options, &relay)` still sets the device's. `Engine::sync_status(repository)` now reads `NXS_SESSION` like `Engine::open`, and `sync_status_with` stays the device's. `nxs-v2` calls the environment's functions when `NXS_SESSION` is set.
- Instead of: a session field in `Options`, which would change a seam type the owner approved (NEX-96); or a method on an open engine, which would set the relay after the database had opened without it.
- Topics: seam, sync, sessions
