# 2026-12-14 · NXS-404 · A signed-in session reaches its relay only through the relay function

- Decided by: coder on NXS-404
- Why: RFC 0011 has a signed-in session reach manufakt.io's relay "as a signed-in device does", and NXS-457 keeps the stage's relay in the session's `member.toml`. A plain open of a session whose `member.toml` holds a `[manufaktio]` table therefore connects to no relay, as a signed-in device's does (NXS-403): only `Engine::with_relay` connects it, with a token. The relay still counts as the session's, so `Engine::sync_status` reports it, and `nxs sync` and `nxs session end` reopen the session on the relay function before they wait for the relay.
- Instead of: connecting the fixed relay without a token on every command of the session, which manufakt.io's relay refuses, and which `nxs sync` would do once more before it reopens on the relay function.
- Topics: sync, manufaktio, sessions, relay
