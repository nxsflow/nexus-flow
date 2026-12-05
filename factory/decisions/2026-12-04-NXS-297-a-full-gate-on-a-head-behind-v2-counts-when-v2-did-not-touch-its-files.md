# 2026-12-04 · NXS-297 · A full gate on a head behind v2 counts when v2 did not touch its files

- Decided by: Carsten
- Why: a full gate takes more than an hour, so each merge into `v2` restarted the clock for every other open PR (three times in a row for #313 on 2026-12-01). A PR may now be merged on a full gate that is green on a head behind `v2` when GitHub reports it mergeable with no conflicts, its own required checks are green on its head, and none of the files it changes were changed in `v2` since that head; otherwise the full gate on the current `v2` stays required. The push run on `v2` after the merge still runs the full gate, so a break shows up there within the hour. The owner answered "Ja" on NXS-297.
- Instead of: requiring the full gate on a head that contains the current `v2` for every merge, at the cost of a new full run after each merge into `v2`.
- Topics: factory, merge-rule, ci, gates
