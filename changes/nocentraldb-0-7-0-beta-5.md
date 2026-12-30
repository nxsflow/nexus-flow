---
type: fix
tickets: [NXS-681]
introduced: 0.704.0-alpha.2
facade: none
---
nexus-flow now builds on NoCentralDB 0.7.0-beta.5, and the `no_key_store` error on macOS names what the keychain failed at and its status number.

## Symptom
When the macOS keychain failed, `no_key_store` said only that no key store was reachable, so a report could not tell a locked keychain from a missing entry or a refused access.

## When
On macOS, when the keychain refused to read, write or remove the device's keys.

## Cause
NoCentralDB 0.7.0-beta.4 dropped the keychain's status from its error.

## Fix
With NoCentralDB 0.7.0-beta.5 the error says whether reading, writing or removing failed and gives the keychain's status number, such as `with status -25308`; nexus-flow passes it on in `no_key_store`. Nothing has to be run. Two commands that write the same database at the same time still wait for each other, and a write now also reads what another process wrote before it.
