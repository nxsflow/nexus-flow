---
type: fix
tickets: [NXS-300]
introduced: cycle
---
`nxs factory install` no longer opens the database, so it works without a key store.

## Symptom
`nxs factory install` failed with `no_key_store`.

## When
The machine had no key store, such as a cloud container whose checkout holds `nexus-flow.toml`.

## Cause
`nxs factory install` opened the database, which needs a key store, although it does not use it.

## Fix
`nxs factory install` opens no database and works without a key store. In the library, `Engine::factory_install(repository, update)` takes the repository instead of an open engine.
