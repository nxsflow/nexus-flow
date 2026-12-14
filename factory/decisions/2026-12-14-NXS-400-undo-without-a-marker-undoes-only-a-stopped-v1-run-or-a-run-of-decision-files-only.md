# 2026-12-14 · NXS-400 · Undo without a marker undoes only a stopped v1 run or a run of decision files only

- Decided by: pm (2026-12-14, on NXS-400)
- Why: RFC 0008 promises `nxs migrate --undo` for a run stopped on another replica (the `run_elsewhere` refusal) and for a run of decision files only, which writes no marker; a complete run of a v1 workspace is undone on the devices that wrote a marker ("Rolling back"), so a device without one keeps refusing it with "not marked".
- Instead of: undoing any run of the workspace that is not undone from a device without a marker, which goes further than the RFC.
- Topics: migration
