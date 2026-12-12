# 2026-12-12 · NXS-457 · nxs sign-in --device --wait sets the session's relay before the session's relay token exists

- Decided by: pm
- Why: RFC 0011 has `--wait` set the session's relay to the stage's, and the relay token that reaches it comes with NXS-404, which pm starts right after NXS-457 merges; nothing ships stable in between. Until NXS-404, a signed-in session's `nxs sync` is refused by manufakt.io's relay, `nxs session end` with unconfirmed writes waits out its `--timeout`, and `nxs sync --status` reports `sign_in: null` for a session (its `signed_in`/`required` comes with NXS-404's relay function).
- Instead of: holding back the relay change until NXS-404, which would leave `member.toml` disagreeing with the RFC's step 4 and the `conflict` rule.
- Topics: manufaktio, sessions, sync
