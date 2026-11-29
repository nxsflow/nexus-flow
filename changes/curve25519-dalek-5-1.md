---
type: changed
---
[en]
`nxs` now links curve25519-dalek 5.1.0, which fixes RUSTSEC-2026-0620 in its AVX-512 backend. The released binaries never used that backend, so no signature check was affected.
[de]
`nxs` linkt jetzt curve25519-dalek 5.1.0, das RUSTSEC-2026-0620 im AVX-512-Backend behebt. Die veröffentlichten Binärdateien haben dieses Backend nie benutzt, keine Signaturprüfung war betroffen.
