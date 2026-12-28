---
type: feature
tickets: [NXS-636, NXS-544, NXS-609]
facade: changed
---
`nxs init` and `nxs factory install [--update]` install the default factory into the repository's factory space, with texts that hold for any repository (RFC 0013, "The default factory").

## Problem
The factory's rules live in the factory space, but nothing put the shipped defaults there, so a new repository started with an empty one. The shipped texts also named files under `factory/` and lacked the roles' `prime` block, so a fresh install's `nxs prime` printed neither GENESIS nor the goals.

## Use
`nxs factory install` writes each missing part (FACTORY, CONFIG, the pm and coder roles, the status note's template and the merge gate's prompt, rules and schema) into the factory space, each with a change of source `shipped-default`, plus the merge gate's workflow into `.github/workflows/merge-gate.yml`. It reports each part's state: `written`, `current`, `older_default` (with `--update`, `updated`), `team` or `retired`. A part the team changed is never touched. It runs on a person's device. `nxs init` runs it last, and its checklist has a "factory space" row. On the seam, `Engine::factory_install(&self, repository, update)` is now a method of an opened engine, and `Init` gains `factory_space`. `nxs factory propose` and `nxs factory edit` refuse a text that holds HTML with `factory_text_has_html` and the first line that holds it; GENESIS may still hold its owner-rules mark.
