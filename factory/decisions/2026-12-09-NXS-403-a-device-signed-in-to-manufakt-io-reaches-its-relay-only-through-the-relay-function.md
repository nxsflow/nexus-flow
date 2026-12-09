# 2026-12-09 · NXS-403 · A device signed in to manufakt.io reaches its relay only through the relay function

- Decided by: coder on NXS-403
- Why: `nxs sign-in` clears the fixed `relay` in `device.toml` and keeps only `[manufaktio] stage`, so the stage's relay is reached only by `nxs sync` through `Engine::with_relay` with a token; a fixed relay would make every plain command connect once without a token, which RFC 0001 says nothing in nxs may depend on. Plain commands on a signed-in device therefore queue their writes for `nxs sync`. A relay set later with `nxs sync --relay` takes precedence and gets no token, and `sign_in` is then `null`.
- Instead of: writing the stage's relay as the fixed relay and reopening on the relay function only in `nxs sync`; giving every command the relay function, which asks the backend for a token on every command.
- Topics: sync, manufaktio, relay
