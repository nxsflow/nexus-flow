---
type: fix
tickets: [NXS-631]
introduced: 0.703.0-alpha.11
---
`nxs session request-pairing` no longer tells the person to run `nxs sign-in --device` when the device code it asked for ends without a sign-in.

## Symptom
The run failed with `sign_in_expired`, `sign_in_denied`, `forbidden`, `sign_in_required` or `timeout` and advised `nxs sign-in --device` or `nxs sign-in --device --wait`, a different flow from the one the person was in.

## When
A session that held no sign-in ran `nxs session request-pairing`, and the device code lapsed unconfirmed, the person cancelled it on the broker's page, the broker refused a person who is not a member of manufakt.io, the run's `--timeout` ran out while the code waited, or the session's key file `sign-in.key` was missing, no key or another key than the code's.

## Cause
`nxs session request-pairing` waits for its code in the same loop as `nxs sign-in --device --wait`, whose messages named only that command.

## Fix
These errors now say to run `nxs session request-pairing` again, with the same `--stage` when one was given, such as `run nxs session request-pairing --stage staging again`. `nxs sign-in --device --wait` still names `nxs sign-in --device`, and its `forbidden` for a person who is not a member now also says to run it again once they are.
