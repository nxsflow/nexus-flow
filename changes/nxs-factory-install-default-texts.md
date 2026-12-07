---
type: feature
tickets: [NXS-140]
---
`nxs factory install` writes the factory's default texts in place of the placeholders.

## Problem
`nxs factory install` wrote placeholders, so a team had to write the factory's texts itself.

## Use
`nxs factory install` writes `FACTORY.md` (how work moves, from ticket to merge), `CONFIG.md` (the values a team fills in), `roles/pm.md`, `roles/coder.md` and `status-note.md` (the daily note's template, which asks the writer not to name customers or third parties). A repository that installed a placeholder sees it as `older_default`, and `nxs factory install --update` replaces it.
