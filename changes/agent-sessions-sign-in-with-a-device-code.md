---
type: feature
tickets: [NXS-457]
facade: breaking
---
An agent session in a container without a browser signs in to manufakt.io with a device code:
`nxs sign-in --device` prints the code, the person confirms it on the broker's page, and
`nxs sign-in --device --wait` keeps the session's sign-in for up to 12 hours.

## Problem
pm and the sessions it starts run in containers such as Claude Code cloud sessions, with no
browser and no key store, so `nxs sign-in` could not sign them in to manufakt.io at all.

## Use
Run as the session (`NXS_SESSION` set), `nxs sign-in --device --stage staging` prints
`{stage, session, state: "waiting", user_code, verification_uri, verification_uri_complete,
expires_at, previous_revoked}` and returns at once; over an earlier sign-in it first revokes
that one at the broker. Show the person the page and the code in the session's own
conversation; the code lasts ten minutes and is never written to a ticket or a log. Then
`nxs sign-in --device --wait [--timeout <seconds>]` waits until the person confirms and prints
`{stage, session, state: "signed_in", signed_in_until, account_identity}`. The session's
`member.toml` then names the stage and the stage's relay, and `nxs sync --status` reports
`signed_in_until`, so pm can ask the person to confirm again before the 12 hours end. A cancelled
sign-in fails with `sign_in_denied`, an ended code with `sign_in_expired`, and a person who is not
a member of manufakt.io with `forbidden`. As a session, `nxs sign-out` and `nxs session end`
revoke the sign-in at the broker and remove `sign-in.keys`.
