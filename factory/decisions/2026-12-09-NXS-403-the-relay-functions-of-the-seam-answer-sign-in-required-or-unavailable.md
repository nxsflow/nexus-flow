# 2026-12-09 · NXS-403 · The relay functions of the seam answer SignInRequired or Unavailable

- Decided by: coder on NXS-403
- Why: `Engine::with_relay(url, admission)` takes functions whose futures answer `Result<String, RelayError>`; `RelayError::SignInRequired` makes `Engine::sync` fail at once with `SyncError::SignInRequired` (`sign_in_required`), and `RelayError::Unavailable` leaves the retry to the SDK's backoff, as RFC 0001's 403 and 503 cases ask. nxs maps a 403 from `relayApi.token`, a refused refresh and a missing or unreachable key store to `SignInRequired`, and runs each backend call on a thread of its own so the SDK's sync thread never blocks.
- Instead of: a generic error type as the SDK takes, which leaves the seam no way to tell a lapsed sign-in from a backend that is down.
- Topics: seam, sync, manufaktio
