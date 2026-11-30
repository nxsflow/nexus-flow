# 2026-11-30 · NEX-146 · A goal's status change keeps its place and statusAt unless they change

- Decided by: coder on NEX-146
- Why: RFC 0005 gives `statusAt` as since when the goal has had its status, and `statusComment` as why it last changed, but not what setting the status a goal already has does. `nxs goal status` then keeps `statusAt`, and keeps the rank of a goal in focus set to `focus` again unless `--before` or `--after` moves it; a new status without `--comment` clears the old reason, which no longer explains it. `statusBy` is written on every status change and every move, as the member that set the status and the rank. A move writes `rank` and `statusBy` of that goal alone.
- Instead of: a new `statusAt` and a rank last in the order on every `nxs goal status`, which would move a goal in focus to the end when a person only adds a comment.
- Topics: goals, ranking, store, v2
