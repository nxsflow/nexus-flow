---
type: feature
tickets: [NXS-639]
facade: changed
---
`nxs factory import` reads a checkout's `factory/` folder from the base branch into the factory space, and `--check` proves the space holds it.

## Problem
A repository that keeps its rules in `factory/` had no way to move them into the factory space. The switch also needs proof that the space holds what the files held.

## Use
On an owner's device in a checkout, `nxs factory import [--base <ref>] [--skip <path> …]` reads `factory/` from the base branch's newest commit, never the working tree. It reports each file with one of these states:

- `imported`: the part held no text, and gets the file's text.
- `replaced`: the part held a default nexus-flow shipped, any version, and gets the file's text.
- `unchanged`: the part already holds the file's text.
- `differs`: the part holds a team's other text. It isn't overwritten; a proposal of the file's text is written instead, and no second one while that one is open. Its key is in `proposal`. GENESIS is also `differs`, with `note: "repository_space_genesis_differs"`, while the factory space holds none and the repository space's GENESIS isn't the file's text: someone edited it there, and a person decides.
- `skipped`: the file was named with `--skip`.
- `not_imported`: `GOALS.md`, the decisions, and any file no part holds.

FACTORY, CONFIG, status-note, the merge gate's three files, GENESIS and each role are imported. Every write has a change of source `import` whose reason names the commit. A replaced default stays readable in `nxs factory history` and with `nxs factory show --at`. A file with HTML or an image, or a role whose front matter isn't a `prime` block, refuses the whole import with `factory_import_refused`, naming each file and line; nothing is written.

`nxs factory import --check` writes nothing. It prints `{commit, checked, differences: [], space_only}`, where `space_only` lists the parts only the space holds, for information. It fails with `factory_import_differs`, naming the files, while the space doesn't hold a file's text. A table's padding isn't a difference.

On the library seam, `Engine::factory_import(base, check, skip)` returns `FactoryImport`. The factory's proposal error gains `ImportRefused`, `ImportNeedsACheckout` and `ImportBaseMissing`.
