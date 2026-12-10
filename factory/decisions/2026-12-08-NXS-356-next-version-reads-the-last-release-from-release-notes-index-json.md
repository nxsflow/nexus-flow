# 2026-12-08 · NXS-356 · next-version reads the last release from release-notes/index.json, and none without it

- Decided by: coder on NXS-356
- Why: As at NoCentralDB, the last release is never inferred from a `vX.Y.Z` tag, because a refused release tag stays in place. The index NXS-359 adds is read in NoCentralDB's shape, `{"releases": [{"version": "X.Y.Z", "stage": "release", …}]}`, as it stands at the head; the highest `stage: release` entry is the last release. Until the file exists there is none, so the target is the workspace version (`0.700.0`), whatever the fragment types. `release-notes.json`, v1's feed, is not read: its stable ring ends with v1.
- Instead of: reading the last stable from the `stable` ring of `release-notes.json`, or from the newest `vX.Y.Z` tag.
- Topics: release, versioning
