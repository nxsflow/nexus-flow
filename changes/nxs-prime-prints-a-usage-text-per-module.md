---
type: feature
tickets: [NXS-343]
---
v2's `nxs prime` now starts with how to use `nxs`: a short fixed text for each of the modules nxs, goals, tickets and decisions, in that order.

## Problem
A session had to learn the commands it needs, and the rules `--help` does not teach, from elsewhere.

## Use
Each text gives the few commands a session needs and the rules `--help` does not teach. JSON starts with `usage`, a list of `{module, text}`; Markdown and the screen start with "Using nxs", one section per module. The texts are built into `nxs`, so every session of one version reads the same lines, with or without a role block and before the first sync. The library gains `Engine::usage()`, which returns the same texts without opening a database.
