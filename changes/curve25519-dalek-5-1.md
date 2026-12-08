---
type: security
tickets: [NEX-264]
---
`nxs` now links curve25519-dalek 5.1.0, which fixes RUSTSEC-2026-0620 in its AVX-512 backend. The released binaries never used that backend, so no signature check was affected.
