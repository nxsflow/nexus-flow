---
type: feature
tickets: [NXS-400]
---
`nxs migrate --undo` now rolls back a run stopped on another device, and a run that moved decision
files only, on a device whose workspace carries no marker.

## Problem
`--undo` found the run through the marker in `.nxs/migrated.toml`, which only the device that ran
the move writes. When `nxs migrate` refused with `run_elsewhere` because the device that started
the run was gone, `--undo` on any other device refused with "not marked" instead of undoing the
stopped run. A repository that moved only its `factory/decisions/` files had no marker at all, so
its run could not be undone.

## Use
Run `nxs migrate --undo` in the repository. Without a marker, it finds the run from the space's
records of the workspace (or of the repository's decision files, when there is no v1 workspace)
and undoes the latest run that is not undone yet, when it is a run of a v1 workspace that stopped
before it was complete, or a run of decision files only. It deletes the run's tickets, writes one decision
that supersedes the decisions the run wrote, and sets the run `undone`. The v1 workspace on that
device is left as it is, and the decision files stay in git. A complete run of a v1 workspace is
undone on a device that carries the marker; on a device without one, and with no run left to
undo, `--undo` still refuses with "not marked".
