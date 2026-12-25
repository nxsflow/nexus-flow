---
type: fix
tickets: [NXS-629]
introduced: 0.702.0
---
`nxs sign-in --device --wait` and `nxs session request-pairing` no longer report a device code that ran out as "not a member of manufakt.io".

## Symptom
The wait failed with `forbidden`: "the broker refused the sign-in: the person who confirmed it is not a member of manufakt.io (manufaktio:member)", although nobody had confirmed anything and the account was a member.

## When
The person did not confirm the code before it ran out, and the broker answered the next poll with `invalid_grant` rather than `expired_token`.

## Cause
`nxs` read every `invalid_grant` on a device code as a membership refusal.

## Fix
An `invalid_grant` at the code's end, or a few seconds before it, now fails with `sign_in_expired`, "the code ended before the person confirmed it"; run `nxs sign-in --device` for a new code. An earlier `invalid_grant` is `forbidden`, "the broker refused the code". `forbidden` with `manufaktio:member` now comes only when the broker's `access_denied` says the person is not a member of the group the client requires; any other `access_denied`, such as the person pressing "Abbrechen", is `sign_in_denied`.
