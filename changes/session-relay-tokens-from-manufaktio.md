---
type: feature
tickets: [NXS-404]
facade: changed
---
An agent session signed in to manufakt.io with `nxs sign-in --device` now syncs through
manufakt.io's relay: `nxs sync` gets a relay token from manufakt.io's backend with the session's
own sign-in before each connect, and `nxs session end` ends the session through that relay.

## Problem
After `nxs sign-in --device --wait`, a session's relay was manufakt.io's, but `nxs sync` reached
it without a relay token, so the relay refused the session: every sync ran into its timeout, and
`nxs session end` of a session holding spaces waited out its `--timeout` and kept the session.
`nxs sync --status` reported `sign_in: null` for the session.

## Use
Run as the session (`NXS_SESSION` set), `nxs sync` asks the stage's backend for a relay token
with the access token in the session's `sign-in.keys` and syncs through the stage's relay; an
access token the backend no longer takes is refreshed once and the call is tried again. When the
sign-in has ended or was revoked, `nxs sync` fails at once with `sign_in_required`, and
`nxs sync --status` reports `sign_in: "required"` until pm runs `nxs sign-in --device` again; a
backend that is down is tried again until `--timeout`. `nxs session end` leaves the session's
spaces and waits for the relay's confirmation through the same relay token. Other commands of a signed-in session no
longer connect to the relay without a token, as on a signed-in device. `nxs sync --relay <url>`
still moves a session to another relay, which then has no sign-in to manufakt.io. On the seam,
`record_session_sign_in` records what a renewal found, and `Engine::sync_status` reports it for a
session.
