# 2026-11-29 · NEX-264 · curve25519-dalek 4.1.3 is accepted under RUSTSEC-2026-0620 until 2027-02-28

- Decided by: coder on NEX-264
- Why: 4.1.3 picks the affected AVX-512 backend only when built on nightly (`cfg(all(curve25519_dalek_backend = "simd", nightly))` in its `backend/mod.rs`), every workflow builds on stable 1.99.1, and no build sets `RUSTFLAGS`, `target-cpu` or a `curve25519_dalek_backend` cfg; 4.x has no fixed release and it reaches us only through NoCentralDB. Three months, the runbook's bound for low, because no build of ours can reach the defect.
- Instead of: an expiry at the next regular release, which would turn the gate red again without anything we could change, since only a NoCentralDB pin move removes 4.1.3.
- Topics: dependencies, security, nocentraldb
