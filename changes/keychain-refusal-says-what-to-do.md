---
type: fix
tickets: [NXS-525]
introduced: 0.701.0-beta.1
facade: breaking
---
When the macOS keychain refuses `nxs` the device's keys, `nxs` now says so with its own error kind,
`key_store_access_denied`, and tells you what to do.

## Symptom
On a Mac whose keychain holds the device's keys, `nxs` failed with `no_key_store`, as if the
computer had no key store, and gave advice for a cloud session that did not apply.

## When
The keychain was unlocked and held the device's keys, but refused them to the build of `nxs` that
asked, such as a build signed differently from the one that stored the keys.

## Cause
NoCentralDB reported this refusal like a key store it could not reach. NoCentralDB 0.6.0-beta.3
tells the two apart, and lets every build signed by the same team keep opening the keys.

## Fix
`nxs` now uses NoCentralDB 0.6.0-beta.3. A refusal prints `key_store_access_denied` in `--json`,
names the keychain item, and says to allow `nxs` to use it in Keychain Access or to run a signed
release of `nxs`. A key store that cannot be reached, a locked keychain among them, still prints
`no_key_store`. For an embedder of `nexus-flow-facade`, `InitError` gains the variant
`KeyStoreAccessDenied { reason }`; an exhaustive match on `InitError` needs an arm for it.
