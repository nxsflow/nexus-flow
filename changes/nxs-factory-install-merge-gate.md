---
type: feature
tickets: [NXS-174]
---
`nxs factory install` also installs the merge gate's defaults under `factory/merge-gate/`.

## Problem
A repository had no default files to set up the merge gate from.

## Use
`nxs factory install` writes `gate.toml` (`default = "owner"`, the `owners` and `verdict_authors` lists to fill in, and one `pm` rule for a pull request that only carries out the owner's decisions), `verdict.schema.json` (the verdict's format 1), `prompt.md` (the instructions for the sub-agent that writes the verdict) and `github-workflow.yml` (the workflow to copy into `.github/workflows/merge-gate.yml`). Until `owners` and `verdict_authors` are filled in, the gate sends every pull request to the owner.
