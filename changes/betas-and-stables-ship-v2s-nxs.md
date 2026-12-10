---
type: breaking
tickets: [NXS-413]
---
install.sh installs `nxs` alone; it no longer creates the `nxf`, `nxm` and `nxc` links.

## Problem
v2 ships one binary, `nxs`, and the v1 names `nxf`, `nxm` and `nxc` are retired. A fresh install still created those three links, which only led to a refusal, and the beta and stable pipeline still built and checked v1's binary.

## Use
Install a beta or stable with `curl -fsSL https://nxsflow.com/nxs/install.sh | sh` (add `NXF_CHANNEL=beta` for the beta), then run `nxs`. Every release is built from v2's `nxs` for the four platforms, and the pipeline checks each archive with that binary's own `nxs self-update` before anything is published.

## Migration
Call `nxs` instead of the old names. On an install that v1 made, the links stay where they are and point at `nxs`, which runs no command under those names and says which command replaces them: `nxf is retired in v2; its counterpart is nxs ticket`, `nxm is retired in v2; its counterpart is nxs decision`, and `nxc is retired in v2, and v1's chat with it; its counterpart is nxs factory`. A fresh install has no `nxf`, `nxm` or `nxc` at all.
