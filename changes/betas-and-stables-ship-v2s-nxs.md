---
type: internal
tickets: [NXS-413]
---
Betas and stables are built from v2's `nxs` for the four platforms, and the release checks every archive with that binary's own `nxs self-update` before anything is published. install.sh installs `nxs` alone: it no longer creates the `nxf`, `nxm` and `nxc` links, and leaves the ones a v1 install made, which v2's `nxs` answers as retired.
