# 2026-12-12 · NXS-448 · The QR code and the words go to the terminal, and stdout carries one JSON object

- Decided by: coder on NXS-448 (two-way door, in RFC 0001 "Pairing through the relay")
- Why: a person reads the QR code and the fingerprint words while `nxs device join` or `nxs sign-in` waits; when stdout is not a terminal they go to stderr, so stdout still holds the one JSON object printed once the pairing completed, `{member_id, account_fingerprint, account_identity, state, invitation, way}`, the shape of `nxs device join --answer` plus `way`. `member_id` comes from `Db::member()`, which the pinned SDK has (NOC-661). A lapsed, declined or stopped pairing keeps the sign-in and fails with its own code: `pairing_expired`, `pairing_declined`; a relay without the account's mailbox fails with `unknown_mailbox`.
- Instead of: JSON lines for the waiting state on stdout; the QR code inside the JSON; mapping a lapsed pairing to `timeout`.
- Topics: pairing, cli, json, errors
