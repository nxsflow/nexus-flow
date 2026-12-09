---
type: feature
tickets: [NXS-374]
facade: none
---
`nxs member remove` now deletes a role session's ad-hoc space once that session was its only member besides pm, so pm's own `nxs session end` succeeds after pm has removed its sessions.

## Problem
pm administers one ad-hoc space per role session. Removing the session left pm as the space's last admin, so `nxs session end` refused pm with `conflict` for as long as any such space stood.

## Use
pm runs `nxs member remove <member>` for every session it archives, as before. It prints the same row. When the session was the only other member of its ad-hoc space, the remove also deletes the session's role record and the space's kind marker there. `nxs session end` then leaves that space behind. It still refuses with `conflict` for any other space the session is the last admin of.
