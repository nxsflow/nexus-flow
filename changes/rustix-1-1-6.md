---
type: security
tickets: [NEX-266]
---
`nxs` now links rustix 1.1.6, which fixes RUSTSEC-2026-0486: its extended-attribute functions could mark unwritten memory as initialized when given an empty buffer. `nxs` reads extended attributes only while unpacking archives through the tar crate.
