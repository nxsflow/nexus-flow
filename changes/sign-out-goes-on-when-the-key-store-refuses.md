---
type: fix
tickets: [NXS-576]
introduced: 0.701.0-beta.1
facade: breaking
---
`nxs sign-out` no longer gets stuck when the key store will not give `nxs` the sign-in's refresh
token, and a keychain that refuses that token is reported as `key_store_access_denied`, with what
to do.

## Symptom
`nxs sign-out` failed with `no_key_store` and left the device signed in, so `nxs sync` never
offered the setup again. `nxs sign-in` and `nxs sync` reported the same `no_key_store` on a Mac
whose keychain works, and its hint spoke of a cloud session.

## When
The macOS keychain held the refresh token but refused it to the running build of `nxs`, such as a
build signed differently from the one that stored it, or the key store could not be reached.

## Cause
`nxs sign-out` stopped as soon as it could not read the refresh token, before it removed the
sign-in. And `nxs` reported every key store failure of the refresh token as a key store it could not
reach.

## Fix
`nxs sign-out` skips the revoke when it cannot read the refresh token, says in one warning line
which key store item to remove (service `nexus-flow`, account `manufaktio-<stage>`), and removes the
sign-in, so the next `nxs sync` offers the setup again. When the keychain holds that item but
refuses it, `nxs sign-in` and `nxs sync` print `key_store_access_denied`, name the item, and say to
allow `nxs` to use it in Keychain Access or to run a signed release, as for the device keys. A locked keychain still prints `no_key_store`, and says to unlock it. The
`no_key_store` hint now gives that advice too, before the steps for a cloud session. For an
embedder of `nexus-flow-facade`, `SyncError` and `RelayError` gain the variant
`KeyStoreAccessDenied`, and `KEYCHAIN_ADVICE` holds the advice; an exhaustive match on either enum
needs an arm for it.
