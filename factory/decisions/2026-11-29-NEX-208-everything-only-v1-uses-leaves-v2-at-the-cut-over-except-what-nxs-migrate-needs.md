# 2026-11-29 · NEX-208 · Everything only v1 uses leaves `v2` at the cut-over, except what `nxs migrate` needs

- Decided by: Carsten
- Why: The RFCs retired foundation, core, facade, sync, service, server, chat and the run crates, but said nothing of `cli`, `memory`, `nxs-init`, `nxs-ui`, `guide`, `fold-ddb`, `plugin-probe` or `agent-sidecar`, nor when `nxs migrate` stops being offered. Everything only v1 uses leaves `v2` at the cut-over, except what `nxs migrate` needs to read v1 (`foundation`, `core`, `memory`'s reducers); those stay until a later release, which the owner sets, drops `nxs migrate`, at the earliest once every repository the owner owns has moved. This unblocks NEX-195 (after the cut-over) and NEX-197 (after that later release). RFC 0001 says so.
- Instead of: (b) deciding crate by crate, in a ticket each, as each module lands.
- Topics: migration, crates, v1, v2
