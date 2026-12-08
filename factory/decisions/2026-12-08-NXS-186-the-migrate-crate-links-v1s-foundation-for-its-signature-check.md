# 2026-12-08 · NXS-186 · The migrate crate links v1's foundation for its signature check

- Decided by: coder on NXS-186
- Why: verifying checks each record's payload against the op's v1 signature, and only `nxs_foundation::signing::verify` knows v1's signature scheme. `nxs-foundation` was already a dev-dependency of the crate, so making it a normal dependency leaves Cargo.lock unchanged. The skeleton test now allows it beside the reducers; the crate still reads v1's data by its format.
- Instead of: a copy of v1's Ed25519 check, which needs a new crypto dependency; or skipping the signature check that RFC 0008 asks for.
- Topics: migration, dependencies
