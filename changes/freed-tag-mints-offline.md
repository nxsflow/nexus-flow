---
type: feature
tickets: [NXS-254]
---
A member that took over a freed tag now creates tickets, goals and requests offline once its copy holds a key it created itself with that tag.

## Problem
A member that took over a freed tag needed a completed `nxs sync` in the current session before it could create tickets, goals or requests (`not_synced`), even after it had already created a key with that tag.

## Use
Once the member's copy holds a key it created itself with the tag, it creates tickets, goals and requests offline. Until then it still needs a completed `nxs sync` in the current session first (`not_synced`).
