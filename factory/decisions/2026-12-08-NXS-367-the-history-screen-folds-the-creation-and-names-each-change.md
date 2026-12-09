# 2026-12-08 · NXS-367 · The history screen folds the creation by author, time and outcome, and names each change

- Decided by: coder on NXS-367
- Why: v1 wrote a ticket's creation as one op per field, all with the creator's author and time, and sometimes a `task/item/create/` op first. So the screen folds the first op and the ops right after it that share its author, its time and its outcome into one "created" line, without reading the kinds; an op the move did not apply, or one by another author or at another time, keeps its own line. Each other op gets a name from its target, op and field ("title changed", "done-when changed", "holder changed", "link added", "note added"); a kind with no name shows as v1 wrote it, and an op the move did not apply adds its outcome in brackets ("title changed (no effect)"). The name is the line's last column, so the value of NXS-366 can follow it
- Instead of: folding exactly six ops, or only kinds in a fixed list, which breaks on a v1 version that wrote other fields at creation; leaving out the ops the move did not apply
- Topics: cli-output, nxs, history
