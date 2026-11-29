# 2026-11-29 · NEX-100 · nxs session end runs as the session and opens no device database

- Decided by: coder on NEX-100
- Why: `nxs session end` ends the session `NXS_SESSION` names, so it opens that session's database the way `Engine::open` does, from the environment, and never the device's. A cloud session's machine has no device database, and opening one would create it. Without `NXS_SESSION` it refuses with `validation` before it opens anything. Every other nxs-v2 command still runs as the device (decision 2026-11-24, NEX-102). It prints `{"session": "<id>"}`.
- Instead of: opening the device and switching with `as_session`, which needs the device's keys and database on every session's machine; or taking the session id as an argument, which RFC 0001's `nxs session end` does not have.
- Topics: sessions, nxs, seam
