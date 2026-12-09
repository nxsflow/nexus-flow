# 2026-12-09 · NXS-403 · nxs sign-in stores nothing when the backend's answer cannot be read

- Decided by: coder on NXS-403
- Why: RFC 0001 treats an unreadable `relayApi.accountIdentity` like a known answer, so no account is created; `nxs sign-in` then fails with `io` and a message to run it again later, and keeps neither the refresh token nor the stage, so the device does not try to sync through manufakt.io's relay before its account is settled. The broker's endpoints come from its discovery document, and the loopback callback waits five minutes for the browser.
- Instead of: printing an `account` value for this case, which RFC 0001's four values do not name; keeping the sign-in and leaving the account open until the next sync.
- Topics: manufaktio, cli
