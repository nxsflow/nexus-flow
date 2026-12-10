# 2026-12-09 · NXS-194 · The facade semver gate covers nexus-flow-facade alone and has no baseline until the 0.700 line's first release

- Decided by: coder on NXS-194
- Why: pm asked for the gate to target the new major of `nexus-flow-facade`, or to be retired if `cargo-semver-checks` had nothing to compare. It stays, pointed at the new line. `CONSUMED_SURFACES` holds only v2's seam: `nexus-chat` left with v1's `nxs`, and `nexus-memory` stays only for `nxs migrate`, so no embedder links it from `v2`. A tag below `0.700.0` is v1's facade, another crate under the same name, so `facade::line_baseline` ignores it. An alpha is no plain release either, so until `v0.700.0` exists the gate prints that it has nothing to diff and passes. From the first release of the line on, it diffs against that line's last release, as before.
- Instead of: retiring the gate until the first 0.700 release, which would leave nothing to bring it back once that release is cut; or comparing v2's seam against v1's last tag, a different API under the same name.
- Topics: library-seam, release, ci
