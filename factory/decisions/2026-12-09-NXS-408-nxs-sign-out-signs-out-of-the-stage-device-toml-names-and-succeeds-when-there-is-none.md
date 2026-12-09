# 2026-12-09 · NXS-408 · nxs sign-out signs out of the stage device.toml names, and succeeds when there is none

- Decided by: coder on NXS-408
- Why: `nxs sign-out` takes no flag in RFC 0001, so it signs out of the stage the device signed in to, as `device.toml`'s `[manufaktio] stage` records it. It revokes the refresh token at the broker's revocation endpoint from its discovery document; a broker it cannot reach, or a revocation that fails, is no error, since the RFC revokes only "where it can reach it". It then removes the token from the key store and the `[manufaktio]` table from `device.toml`, so `nxs sync --status` reports `sign_in: null`; a key store it cannot reach fails with `no_key_store` and leaves `device.toml` as it was. A device that is not signed in changes nothing and prints `stage: null` with exit code 0, so signing out twice is safe for a script.
- Instead of: a `--stage` flag; failing with `not_found` on a device that is not signed in; failing when the broker cannot be reached, which would leave a token in the key store the person asked to remove.
- Topics: manufaktio, cli, auth
