---
type: internal
tickets: [NXS-194]
facade: breaking
---
v2's library seam is the crate `nexus-flow-facade` in a new major version (0.700), and v2's binary is the package `nxs`, so `cargo build -p nxs` builds it. They were built as `nexus-flow-seam` and `nxs-v2` until now. v1's facade, its `nxs` and `nxf`/`nxm`/`nxc` binary, and its chat crate leave `v2`; they keep shipping from `main` until v2 moves there. No release has carried the temporary names, so only a build from `v2` that linked `nexus-flow-seam` changes its dependency.
