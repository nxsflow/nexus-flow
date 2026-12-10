# 2026-12-03 · NXS-230 · nxs sync runs as the session NXS_SESSION names, and opens no device database

- Decided by: coder on NXS-230
- Why: RFC 0001 has `nxs sync --relay` set the relay "of the member it runs as", and the member a command runs as is the session's when `NXS_SESSION` names one. A cloud session has no device: opening the device there failed with `no_key_store` and named the pairing steps the session had just run (finding F7). So `nxs sync`, `--relay`, `--status` and `--watch` with `NXS_SESSION` set open that session's database from the environment, as `nxs session end` does (NEX-100), and never the device's. A session that is not running fails with its id named. Without `NXS_SESSION`, `nxs sync` runs as the device as before.
- Instead of: opening the device and switching with `as_session`, which needs the device's keys and database on the session's machine; or a `--session` flag, which RFC 0001's `nxs sync` does not have.
- Topics: sync, sessions, nxs
