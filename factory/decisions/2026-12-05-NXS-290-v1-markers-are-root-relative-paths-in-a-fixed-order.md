# 2026-12-05 · NXS-290 · `v1_markers` lists root-relative paths in a fixed order, the folder with a trailing slash

- Decided by: coder on NXS-290
- Why: the owner chose `v1_markers: [paths]` on NXS-290. A fixed order (`NEXUS_MEMORY.md`, `.nxs-personas/`, `AGENTS.md`, `CLAUDE.md`) keeps the output deterministic. The folder carries a trailing slash, as RFC 0008's table of v1 stores writes it. A marker that cannot be read is not reported, so `init` never fails because of one.
- Instead of: listing the markers in the order the file system returns them, or writing the folder without its slash
- Topics: migration, init, cli-output
