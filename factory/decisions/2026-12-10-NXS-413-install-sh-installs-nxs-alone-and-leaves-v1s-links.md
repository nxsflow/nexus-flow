# 2026-12-10 · NXS-413 · install.sh installs nxs alone and leaves v1's links and sidecar where they are

- Decided by: coder on NXS-413
- Why: v2 ships `nxs` only (RFC 0008, "The installed base"), so a fresh install creates no `nxf`, `nxm` or `nxc` link. The links a v1 install made point at `nxs`, which is v2's once it is replaced, and v2's `nxs` answers each of those names as retired and names its `nxs` counterpart; removing them would take that guidance away from a v1 user. A stale `nxc-agent-sidecar.mjs` from v1 is inert, because v2's `nxs` never reads it, so install.sh no longer touches it. An archive's other members, such as a v1 archive's `nxf-relay` or sidecar, are not extracted.
- Instead of: removing v1's links and sidecar on install, or keeping the links so that `nxf` still starts `nxs` on a fresh install.
- Topics: release, install
