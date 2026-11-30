# 2026-11-30 · NXS-279 · pm merges a PR only when its head contains the current v2

- Decided by: pm (on NXS-279, 2026-11-30)
- Why: #296 and #297 were each green on their own heads, but #297 changed a signature #296 called; merged one after the other, v2 stopped compiling. A gate proves only the tree it ran on.
- Instead of: merging a PR whose full gate ran on a head that does not contain the v2 it merges into; when v2 has moved since, the coder merges v2 in and the full gate runs again.
- Topics: merge, ci, pm
