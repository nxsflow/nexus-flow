# 2026-12-10 · NXS-430 · goal show lists a goal's requests in every status, as the checkout's repository sees them

- Decided by: coder on NXS-430
- Why: RFC 0005 has `nxs goal show` list "the requests that serve the goal" from RFC 0009's `byGoal` index, each as `nxs request list` prints one, and names no status filter. The goal's view lists its tickets in every status, done ones included, so its requests are listed in every status too, `declined` and `done` included, each with its `status`, in `nxs request list`'s order (oldest first, then key). `byGoal` is queried once per status, as NoCentralDB queries it with `goal` and `status` fixed. `direction` is computed for the repository `nexus-flow.toml` names, as `nxs request list` does; a database whose repository is not in the group reads every request as `other`. `Engine::goal` keeps its signature: it reads, and acts for no side.
- Instead of: only `open` and `accepted`, as `nxs request list` gives by default, which would hide from the goal's view what was already delivered or turned down for it; or a `repository` argument on `Engine::goal`, which no other goal read takes.
- Topics: goals, requests, cli, v2
