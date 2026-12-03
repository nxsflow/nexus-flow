# 2026-12-03 · NXS-230 · A session's relay and last sync live in member.toml in its session folder

- Decided by: coder on NXS-230
- Why: RFC 0001 puts a member's relay "in that member's own configuration in the data directory". The device keeps it in `device.toml` beside `device/` (NEX-102); a session's member keeps the same two keys, `relay` and `synced_at`, in the same format, in `sessions/<session id>/member.toml`, beside `member.keys` and outside `db/`, which the SDK owns. `nxs session end` removes it with the folder. RFC 0001's "The local data on disk" names the file. A session's database opens on that relay, `Engine::sync` waits on it and records `synced_at` there, and `--status` reports both; a session never reads the device's file. Setting it for a session that is not running is refused with the session named, and nothing is written.
- Instead of: a field in `device.toml` keyed by session, which would outlive the session and mix two members' settings in one file; or a flag on `nxs session start`, which RFC 0001 does not give and which `nxs sync --relay` already covers.
- Topics: sync, sessions, storage
- Supersedes: 2026-11-24-NEX-102-a-session-member-opens-without-a-relay-until-it-has-a-relay-setting-of-its-own.md
