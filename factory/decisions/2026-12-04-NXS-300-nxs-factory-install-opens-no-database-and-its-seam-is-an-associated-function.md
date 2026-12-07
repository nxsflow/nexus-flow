# 2026-12-04 · NXS-300 · nxs factory install opens no database, and its seam is an associated function

- Decided by: Carsten (on NXS-300, 2026-12-04)
- Why: the command only writes the factory's shipped defaults under `factory/`, yet as a method on an open `Engine` it needed the device's keys and failed with `no_key_store` in a cloud session. `Engine::factory_install(repository: &Path, update: bool)` is an associated function like `Engine::genesis_create`, the command opens no database, and `nxs init` keeps calling it (RFC 0006, "Installing the shipped defaults" and "Public surfaces this RFC brings").
- Instead of: keeping `Engine::factory_install(update: bool)` on an open `Engine`, so a cloud session refreshes the factory's defaults by hand or from a machine with a key store.
- Topics: factory, seam
