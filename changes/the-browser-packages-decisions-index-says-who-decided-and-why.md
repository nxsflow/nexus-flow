---
type: feature
tickets: [NXS-680]
facade: changed
---
The browser package's `decisions(spaceId)` now gives each decision's `decidedBy` and `why`, so a page can show who decided and search the reasons without reading every decision.

## Problem
`decisions(spaceId)` gave the index without who decided and why, so a page that shows them, or searches the reasons, had to call `decision(spaceId, handle)` once per decision.

## Use
Each `DecisionItem` that `engine.decisions(spaceId, filter?)` answers now holds `decidedBy` and `why`, as `decision(spaceId, handle)` gives them. The call takes as long as before. `nxs decision list` prints what it printed before. In the facade, `DecisionIndexLine` has two new public fields, `decided_by: String` and `why: String`: code that builds a `DecisionIndexLine` field by field must set them.
