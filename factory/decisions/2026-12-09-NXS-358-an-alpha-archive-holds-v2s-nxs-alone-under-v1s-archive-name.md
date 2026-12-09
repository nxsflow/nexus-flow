# 2026-12-09 · NXS-358 · An alpha archive holds v2's nxs alone, under v1's archive name

- Decided by: pm
- Why: `alpha.yml` packs `nxf_<version>_<platform>.tar.gz` for the four platforms of `release/platforms`, each holding v2's binary as the member `nxs` (the name v2's self-update extracts) and nothing else: v2 ships no relay, so no `nxf-relay`, and no v1 binary. The archive keeps v1's name so the beta and stable pipeline and install.sh can take the same bytes. Each gets a `.sha256` and a prehashed minisign `.minisig`. The release body is `cargo xtask next-version --notes`: a header line naming the previous alpha, then the fragments since it grouped as Breaking, Features, Fixes, Deprecations, Security, each under its tickets, with `internal` left out; the title is `nexus-flow vX.Y.Z-alpha.N`. A `workflow_dispatch` is a dry run that builds, signs and verifies, and keeps archives and notes as run artifacts instead of a release.
- Instead of: a new `nxs_…` archive name, shipping `nxf-relay` beside `nxs`, or alpha notes in the curated release-note format.
- Topics: release, alpha
