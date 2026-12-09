---
type: feature
tickets: [NXS-188]
---
The move from v1 can be rolled back, so v1 opens and writes the workspace again (RFC 0008, "Rolling back").

## Problem
Once a workspace had moved from v1, there was no way back: v1 no longer opened it, and the run's tickets and decisions stayed in the space.

## Use
The undo restores the v1 workspace's database header and removes its marker, so v1 opens and writes the workspace again. It sets the run `undone`, deletes the run's tickets with their notes, work links and references, late ones from other devices included, and writes one decision that supersedes every decision the run wrote. The migration records stay. Its report lists the deleted tickets another member changed. The `nxs migrate --undo` flag that calls it comes with NXS-189.
