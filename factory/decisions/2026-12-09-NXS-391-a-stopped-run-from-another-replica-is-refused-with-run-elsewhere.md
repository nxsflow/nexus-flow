# 2026-12-09 · NXS-391 · A stopped run from another replica is refused with run_elsewhere

- Decided by: Carsten (on NXS-391, 2026-12-09)
- Why: when `nxs migrate` finds a run in `replaying` or `verifying` that another replica started, it cannot tell a stopped run from one still running on a device that has not synced yet. Two devices replaying into one space would break the verification. So it refuses with `run_elsewhere` and writes nothing; the message names the device that started the run, and tells the team to run `nxs migrate` there, or `nxs migrate --undo` if that device is gone (RFC 0008, "A second run, and a run that stopped").
- Instead of: taking the run over, which is safe only once the other device is known to have stopped, and nothing in the space proves that.
- Topics: migration
