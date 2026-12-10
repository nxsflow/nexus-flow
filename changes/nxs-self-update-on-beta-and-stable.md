---
type: feature
tickets: [NXS-355]
---
v2's `nxs` gains `nxs self-update [--channel beta|stable] [--check]`, carried over from v1.

## Problem
v2's `nxs` could not update itself: only v1 had `self-update`, so a v2 install had no way to move to a newer release on its channel.

## Use
`nxs self-update` asks the release origin for the newest version on the install's channel and, unless `--check`, downloads it, verifies its SHA-256 and its minisign signature against the key built into the binary, and replaces the installed `nxs`. A build without that key refuses to update, error code `verification`. There are two channels, `beta` and `stable`: `--channel` stores the choice in `~/.config/nxf/config.toml`, as v1 did, so an install that chose `beta` under v1 stays on it, and later runs reuse it; any other channel, `alpha` included, is refused with `validation`. An alpha version is never installed, a beta only on the `beta` channel. `install.sh` follows the same two channels and refuses any other `NXF_CHANNEL`.
