---
type: feature
tickets: [NXS-458]
facade: breaking
---
pm's session asks to join the person's account without a scan: `nxs session request-pairing` posts pm's invitation to the account's pairing mailbox at manufakt.io's relay and prints pm's certified invitation once a device of the account accepted.

## Problem
pm joined the person's account only by a pairing request and response copied between pm's session and a device, which a cloud session without the person beside it cannot do.

## Use
As pm's session, started with `nxs session start --role pm --pairing` and signed in with `nxs sign-in --device`, run `nxs session request-pairing [--timeout <seconds>]` as a background task. It prints JSON lines: at once `{"session", "state": "waiting", "fingerprint", "fingerprint_words", "until"}`, and once the person accepted on a device of the account with `nxs member requests`, `{"session", "state": "paired", "member", "invitation"}`. The device then adds pm with `nxs member add <invitation> --role pm`. A declined request fails with `pairing_declined`, a lapsed one or a `--timeout` that ran out with `pairing_expired`, and a relay that holds no mailbox for the account yet with `not_found`: open the requests once on a device of the account and ask again. The seam's counterpart is `Engine::request_pairing`.
