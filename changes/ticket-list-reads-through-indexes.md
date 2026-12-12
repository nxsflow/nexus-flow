---
type: internal
tickets: [NXS-284]
---
`nxs ticket list` with `--status` or `--type` reads only the unarchived tickets of that status and type, through the `byStatus` and `byType` indexes, instead of every ticket of the space, while no goal is in focus. Its output is unchanged.
