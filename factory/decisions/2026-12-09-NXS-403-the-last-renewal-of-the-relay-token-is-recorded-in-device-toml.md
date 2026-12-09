# 2026-12-09 · NXS-403 · The last renewal of the relay token is recorded in device.toml

- Decided by: coder on NXS-403
- Why: RFC 0001 has `nxs sync --status` report `sign_in` "from what the last renewal recorded" without the network; the relay function writes `sign_in = "signed_in"` or `"required"` into `device.toml`'s `[manufaktio]` table beside `stage`, only when it changes, and a 503 records nothing. The SDK drops what a relay function fails with, so the store's `TokenRelay` also keeps the last answer in memory, and `sync` ends at once on `SignInRequired`.
- Instead of: deriving `sign_in` from whether the key store holds a refresh token, which misses a backend that refuses the sign-in and needs the key store on a read the RFC keeps local.
- Topics: sync, manufaktio, storage
