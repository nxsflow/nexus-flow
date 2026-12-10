---
type: feature
tickets: [NXS-415]
facade: changed
---
`nxs release-notes [VERSION]` prints the release notes of the installed version, or of the version you name, from the notes built into `nxs`.

## Problem
The notes of a beta or stable were only on its GitHub release page: from the terminal there was no way to read what the installed `nxs` brought.

## Use
Run `nxs release-notes` for the installed version, or `nxs release-notes 0.700.0` (or `0.700.0-beta.2`) for another one this build carries. `--md` prints the notes file as is, and `--json` prints `{"version", "ring", "markdown"}` with `ring` `beta` or `stable`. An alpha has no notes, since they start at a version's first beta, and a version whose notes this build does not carry is refused with `not_found`.
