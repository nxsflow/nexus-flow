---
type: internal
tickets: [NXS-354, NXS-196]
facade: none
---
The rest of v1's crates leave `v2`: `nxs-init`, `nxs-ui`, `guide`, the five `run-*` crates and the Node agent sidecar, with the CI steps that served them alone. `nexus-memory` keeps only the library `nxs migrate` reads v1's memories with, and `install.sh` no longer takes `NXF_INSTALL_RELAY`. They keep shipping from `main` until v2 moves there; v2's `nxs` never linked them.
