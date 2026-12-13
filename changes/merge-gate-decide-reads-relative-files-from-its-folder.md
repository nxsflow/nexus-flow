---
type: internal
tickets: [NXS-472]
---
`nxs merge-gate decide` reads a relative `--comments`, `--verdict` or `--reviews` path from the folder `nxs` runs in, as `nxs status write` reads its note, also when a caller of `nxs::run_in` or `nxs::run_hosted` names a folder other than the process's working directory. The binary runs in its working directory, so what it reads does not change.
