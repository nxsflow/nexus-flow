# 2026-12-14 · NXS-458 · request-pairing's timeout counts from the posted request, and a dropped handle withdraws it

- Decided by: coder on NXS-458
- Why: RFC 0011 has `--timeout` run out into `pairing_expired` with the request withdrawn. The time counts from the moment the relay accepted the request, which is when the person can first see it; fetching the mailbox record and posting are not counted. A caller of `Engine::request_pairing` that drops the handle before the last event also withdraws the request at the relay, so no device goes on showing a request nobody waits for, and pm is never paired behind the caller's back. The fingerprint in the `waiting` line is the SDK's display, twelve blocks of five digits, as `nxs member requests` shows it, and `until` is RFC 3339 UTC to the second.
- Instead of: counting from the start of the command, which would let a slow relay eat the person's time; leaving a dropped request open until it lapses after 10 minutes.
- Topics: pairing, sessions, cli
