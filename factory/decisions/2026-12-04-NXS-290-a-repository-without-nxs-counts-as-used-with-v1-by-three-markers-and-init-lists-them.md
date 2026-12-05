# 2026-12-04 · NXS-290 · A repository without .nxs/ counts as used with v1 by three markers, and init lists them

- Decided by: Carsten (on NXS-290, 2026-12-04)
- Why: v1's `.nxs/` is a git-ignored link outside the tree, so a fresh clone has none. `NEXUS_MEMORY.md` with v1's generated header, `.nxs-personas/` and v1's `<!-- BEGIN NEXUS v:1` block in `AGENTS.md` or `CLAUDE.md` come only from v1. `nxs init` keeps `v1_workspace` meaning "`.nxs/` is here", adds `v1_markers: [paths]`, and its Markdown says `nxs migrate` has to run where `.nxs/` is (RFC 0008, "A repository whose workspace is not in the checkout").
- Instead of: counting a `.nxs` line in `.gitignore`; counting only `NEXUS_MEMORY.md`; making `v1_workspace` true when a marker is found; reporting nothing new in `nxs init`.
- Topics: migration
