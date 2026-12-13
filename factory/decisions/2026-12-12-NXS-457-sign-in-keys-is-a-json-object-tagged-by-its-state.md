# 2026-12-12 · NXS-457 · sign-in.keys is a JSON object tagged by its state, and signed_in_until is seconds in member.toml

- Decided by: coder on NXS-457
- Why: RFC 0011 names what `sessions/<id>/sign-in.keys` holds but not its format. It is one JSON object whose `state` is `waiting` (`stage`, `device_code`, `expires_at`, `interval`) or `signed_in` (`stage`, `refresh_token`, `access_token`, `access_expires_at`), times in seconds since the Unix epoch by the session's clock. It is written as a temporary file created with mode 0600, synced and renamed over the old one; the refresh holds an exclusive lock on `sign-in.lock` (std's `File::lock`, no new crate). `[manufaktio] signed_in_until` in a session's `member.toml` is a whole number of seconds, as `synced_at` beside it is; `nxs sync --status` prints it in RFC 3339.
- Instead of: TOML for the file (serde_json is already how nxs reads the broker), an RFC 3339 string in `member.toml` (`synced_at` is seconds), or a lock crate such as fs2.
- Topics: manufaktio, sessions, storage
