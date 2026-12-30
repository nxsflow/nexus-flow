---
type: feature
tickets: [NXS-639, NXS-637]
facade: changed
---
`nxs factory copies` lists, writes and checks the copies of the rules pm keeps in its sessions' spaces.

## Problem
A role session isn't a member of the factory space. It reads its rules from copies pm writes into its role's ad-hoc space, but nothing wrote them yet, so every session read its `factory/` files.

## Use
pm runs these:

- `nxs factory copies` lists the newest copy of each text in each session's space: `copies: [{space, role, target, version, copied_at}]`.
- `nxs factory copies --refresh` writes a new copy of FACTORY, CONFIG, GENESIS and the session's role wherever the newest copy isn't the factory space's version. It reports them under `written`. All of a space's copies are written at once, so a session never holds FACTORY without the rest.
- `nxs factory copies --check` compares every copy with the factory space's text at the copy's version: `{checked, differences: []}`. It fails with `factory_copies_differ` when one differs, naming each.

`--refresh` refuses with `factory_files_differ` while the checkout's `factory/` folder holds a text other than the space's, and names the files. A session stops reading its files as soon as it holds a copy of FACTORY. Until `nxs factory import` has run, the space holds the shipped defaults, and copying them would switch the sessions to rules nobody chose. `--ignore-files` writes the copies all the same. Tables count as equal when only their column padding differs.

A session that holds copies can now run `nxs factory propose` for a text it holds a copy of: FACTORY, CONFIG, GENESIS or its own role. Its proposal is made against the copy's version, which is the text the session read, so a person accepts it without a conflict (NXS-637). Before, a session was refused with `factory_space_not_held`. A text it holds no copy of is refused with `factory_copy_missing`.

On the library seam, `Engine::factory_copies(mode)` returns `FactoryCopies`, `same_rendered` and `unpadded` compare a file with a text of the space, and the factory's read error gains `FilesDiffer`.
