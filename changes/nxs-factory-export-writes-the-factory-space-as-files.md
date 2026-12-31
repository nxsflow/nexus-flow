---
type: feature
tickets: [NXS-639]
facade: changed
---
`nxs factory export <dir>` writes every text of the factory space as files into a directory.

## Problem
Once the rules live in the factory space, a person who wants them as files had no way to get them out.

## Use
`nxs factory export <dir>` writes each text into the directory where a `factory/` folder would hold it:

- `FACTORY.md`, `CONFIG.md` and `status-note.md`;
- `GENESIS.md`;
- the merge gate's `merge-gate/gate.toml`, `prompt.md` and `verdict.schema.json`, its rules and schema written as plain TOML and JSON;
- each role, with its `prime` block as front matter, under `roles/`.

It prints each file with its part and version. A file already there is replaced, nothing else in the directory is touched, and a retired role isn't written. `nxs` never reads the directory back.

On the library seam, `Engine::factory_export(dir)` returns the files written as `FactoryExported`.
