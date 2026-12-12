# 2026-12-12 · NXS-457 · nxs sign-in --device --wait that times out fails with timeout and keeps the code

- Decided by: coder on NXS-457
- Why: RFC 0011 bounds the wait with `--timeout` but gives no error for it. The code still waits at the broker, so `--wait` fails with the existing `timeout` code and keeps the device code in `sign-in.keys`; a later `--wait` goes on polling it. A code that ended by the session's clock is `sign_in_expired`, as the broker's `expired_token` is, and the waiting code is then removed, as after `sign_in_denied` and `forbidden`. The device authorization endpoint comes from the broker's discovery document (`device_authorization_endpoint`), as the token and revocation endpoints do for the browser sign-in.
- Instead of: `sign_in_expired` for a timeout, which would tell the agent to ask the person for a new code while the old one still works.
- Topics: manufaktio, sessions, errors
