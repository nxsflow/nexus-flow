---
type: fix
tickets: [NXS-499]
introduced: 0.700.0-beta.1
facade: breaking
---
When `nxs` cannot reach the platform's key store, its error now says why, in the key store's own
words, before the advice for a container.

## Symptom
`nxs init` on a person's own computer failed with `no_key_store` and the message "this machine has
no key store that nxs can reach", followed by advice for a cloud session, without saying what went
wrong with the computer's key store.

## When
The platform's key store, such as the macOS keychain or the Secret Service on Linux, failed,
refused access, or did not exist, while `nxs` opened the device's keys: in `nxs init` and in every
command that opens the device's database.

## Cause
`nxs` replaced NoCentralDB's error, which names the reason, with a fixed text.

## Fix
The message now starts with the reason NoCentralDB gives, such as "no platform keystore is
reachable (access was refused)", and gives the way a cloud session joins after it, as a hint. The
error kind in `--json` stays `no_key_store`. For an embedder of `nexus-flow-facade`,
`InitError::KeyStoreUnavailable` now holds the reason as `KeyStoreUnavailable { reason }`; a match
on the variant needs `{ .. }`.
