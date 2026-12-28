---
type: feature
tickets: [NXS-637]
facade: breaking
---
`nxs factory list`, `nxs factory show` and `nxs factory history` read a repository's rules from its factory space (RFC 0013), with every version and every change.

## Problem
The factory space had no way in: nothing printed the rules it holds, which version of a rule was current, or who changed it and why.

## Use
`nxs factory list` prints every part the factory space holds, with its version, when and by whom it last changed, and the key of a proposal open for it. `nxs factory show config` prints the part as it stands, and `nxs factory show config --at <version>` an earlier version, rebuilt from the history; `--md` prints the text itself, so `nxs factory show role:coder --md > coder.md` writes it to a file. `nxs factory history config` prints the part's changes, newest first, each with its diff and why, and marks an edit no change records. A target is `factory`, `config`, `status-note`, `merge-gate-rules`, `merge-gate-prompt`, `merge-gate-schema`, `genesis` or `role:<name>`. A refusal names its code, such as `factory_part_missing` or `factory_space_not_held`, which a role session gets until it reads its own copies. Library embedders call `Engine::factory_parts`, `Engine::factory_part` and `Engine::factory_history`; the seam's `Error` gains the variant `Factory`, so an exhaustive match over it needs a new arm.
