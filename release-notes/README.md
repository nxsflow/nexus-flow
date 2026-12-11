# Release notes

The curated release notes of nexus-flow, in English (NXS-350, NXS-359).

- **`X.Y.Z.md`**: the notes of one version, one file from its first beta to its stable. The
  GitHub release body of each of its betas and of its stable is this file.
- **`index.json`**: one entry per published beta and stable, added when it is published:

  ```json
  {"releases": [
    {"version": "0.700.0-beta.1", "stage": "beta", "tag": "v0.700.0-beta.1", "date": "2027-01-11"},
    {"version": "0.700.0", "stage": "release", "tag": "v0.700.0", "date": "2027-01-25"}
  ]}
  ```

  `cargo xtask next-version` takes the highest `release` entry as the last release.

An alpha has no file here: its notes are the raw fragments (`cargo xtask next-version --notes`).

- **`v1.json`**: v1's changelog, up to 0.225.0, frozen from the feed v1 wrote at the repository
  root (`{"channels": {"beta": [...], "stable": [...]}}`, items with `type`, `en` and `de`). The
  website changelog lists it below v2's releases (NXS-435). Nothing writes it.

`nxs` embeds every `X.Y.Z.md` here when it is built, and `nxs release-notes [VERSION]` prints them
(NXS-415): the installed version's notes without an argument, `--md` for the file as is, `--json`
for `{version, ring, markdown}`.

## Drafting

`cargo xtask draft-notes X.Y.Z` drafts the file from the fragments under `changes/`; a person
curates it before the beta or stable is published.

- **The first beta** gets the skeleton, in this order: *New in this version*, one line per
  feature; one section per feature, with what it does and how to use it; *Fixed bugs*, the bugs a
  previous beta carried; *Known issues*, each with its workaround. A file that exists is never
  overwritten.
- **A later beta** keeps the curated file and gets *Changes since beta N-1*, one line per fragment
  added since that beta's tag.
- **`--stable`** keeps the curated file, redrafts *Fixed bugs* with only the bugs the previous
  stable carried, and drops *Changes since beta*.

A fix with `introduced: cycle` never appears: no release carried its bug.
