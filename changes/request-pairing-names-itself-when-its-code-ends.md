---
type: fix
tickets: [NXS-631]
introduced: 0.703.0-alpha.11
---
`nxs session request-pairing` no longer tells the person to run `nxs sign-in --device` when the device code it asked for ends without a sign-in.

## Symptom
The run failed with `sign_in_expired`, `sign_in_denied` or `forbidden` and advised `nxs sign-in --device`, a different flow from the one the person was in.

## When
A session that held no sign-in ran `nxs session request-pairing`, and the device code lapsed unconfirmed, the person cancelled it on the broker's page, or the broker refused a person who is not a member of manufakt.io.

## Cause
`nxs session request-pairing` waits for its code in the same loop as `nxs sign-in --device --wait`, whose messages named only that command.

## Fix
These errors now say to run `nxs session request-pairing` again, with the same `--stage` when one was given, such as `run nxs session request-pairing --stage staging again`. `nxs sign-in --device --wait` still names `nxs sign-in --device`, and its `forbidden` for a person who is not a member now also says to run it again once they are.
