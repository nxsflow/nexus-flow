# 2026-12-12 · NXS-448 · A bare nxs device join pairs through the relay, and the three commands by hand stay

- Decided by: coder on NXS-448 (two-way door, in RFC 0001 "Pairing through the relay"; the RFC change waits for the owner)
- Why: `nxs device join` without `--request` or `--answer` was a usage error, so the relay way takes the bare verb: it waits for a scan, or posts a request with `--words`, for the identity manufakt.io's backend gives (`relayApi.accountIdentity`) or `--account <identity>`. `nxs sign-in` runs the same wait, and a lapsed wait is retried with `nxs device join`, without the browser. `nxs device pair <invitation> --through-relay` sends the answer of a scan from `nxs`, with the invitation's text under the QR code. `--request`, `pair` and `--answer` keep their JSON (NXS-275) for a relay without a pairing mailbox and for island mode.
- Instead of: new verbs beside `join`; folding the relay way into `--request`; dropping the three commands by hand.
- Topics: pairing, relay, cli, accounts
