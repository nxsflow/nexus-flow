---
type: feature
tickets: [6j6v.pn9c]
facade: changed
---
The background service now runs channels declared `engine: v2`, and the old engine starts nothing in the new engine's working directory. The new engine is still being built and is not ready for general use.

## Problem
The background service ran only the old engine, so a channel declared `engine: v2` had no run stepped, and the old engine could start sessions in the new engine's clone.

## Use
On every tick the service steps the open runs of each registered workspace that has one, starts their sessions, and keeps the machine awake while one of them works. A workspace that never ran on the new engine costs the service one file check. A run on the new engine works in its own clone beside the workspace, `<workspace>-v2`; from that directory the old engine starts nothing: `nxc send`, `nxc reply` and `nxc withdraw` on the old engine are refused before anything is written, every other command that would start a session there starts none, and each refusal names the workspace's own directory to run it from. Reads, `nxc status` and the new engine's own commands work from there, with the workspace's declarations. For a host embedding `nexus-chat`: an `Engine` opened in `<workspace>-v2` refuses the old engine's verbs the same way, and `v2_bridge` gains `root_of_v2_dir`, `declarations_root` and `service_host`.
