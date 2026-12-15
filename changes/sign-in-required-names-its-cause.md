---
type: fix
tickets: [NXS-503]
introduced: 0.700.0-beta.1
facade: breaking
---
When `nxs sync` fails with `sign_in_required`, its message now names which of the causes ended
the sync, and a key store that cannot be read fails with `no_key_store` instead.

## Symptom
`nxs sync` on manufakt.io's relay failed with `sign_in_required` and the message "the sign-in to
the relay's backend is gone, so no relay token can be had: run nxs sign-in again", even right
after a sign-in that succeeded, without saying why. Signing in again did not always help.

## When
A device or a session signed in to manufakt.io synced through the stage's relay, and the backend
answered `relayApi.token` with 403, or with 401 again after the sign-in was renewed, the broker
refused the refresh token, the key store held no refresh token for the stage, or the key store
could not be read.

## Cause
Every one of these causes became the same error without its reason, and a key store that could
not be read was taken for a sign-in that had lapsed.

## Fix
The message names the cause in parentheses, such as "manufakt.io's backend answered 403
RelayTokenRefused to relayApi.token", "the broker refused the sign-in (invalid_grant)" or "this
device is not signed in to manufakt.io's staging stage"; the error kind in `--json` stays
`sign_in_required`. A key store that cannot be read now fails with `no_key_store` and the key
store's own reason, and `nxs sync --status` no longer reports `sign_in: "required"` for it. For an
embedder of `nexus-flow-facade`, `RelayError::SignInRequired` now holds the reason as
`SignInRequired(String)`, `RelayError::KeyStore(String)` is new, and `RelayError` is no longer
`Copy`; `SyncError::SignInRequired` is now `SignInRequired { reason }`, and
`SyncError::KeyStore { reason }` is new. A match on them needs `(_)` or `{ .. }` and an arm for the
new variants.
