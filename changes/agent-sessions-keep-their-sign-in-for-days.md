---
type: feature
tickets: [NXS-539]
---
An agent session's device-code sign-in to manufakt.io is bound to a key of the session, and lasts
7 days after its last use and up to 30 days, instead of 12 hours.

## Problem
A pm session runs for days or weeks, but its sign-in ended 12 hours after the person confirmed it,
so the person had to confirm a new device code twice a day, and the lanes stopped while they were
away.

## Use
`nxs sign-in --device` and `nxs sign-in --device --wait` work as before. `--device` now also keeps
a new private key in `sign-in.key` in the session's folder, readable by the session's user alone,
and the sign-in is bound to it: every refresh proves the key (DPoP), so a refresh token that leaks
without the key is worth nothing. `nxs sync --status` reports `signed_in_until`, 7 days after the
confirmation or the last refresh and at most 30 days after the confirmation; pm asks the person
for a new code a day before it. A session whose `sign-in.key` is missing or unreadable fails with
`sign_in_required` and signs in again with `nxs sign-in --device`. A session signed in before
this change keeps its sign-in until it ends.
