# 2026-11-29 · NEX-100 · A session id is 16 hex digits drawn when the session starts

- Decided by: coder on NEX-100
- Why: RFC 0001 names `sessions/<session id>/` but not where the id comes from, and `nxs session start` takes no id. `start` draws 16 lowercase hex digits from the process's randomly keyed hasher over the time and the process id, and claims the folder with `create_dir` before it opens the database there, drawing again if the folder exists. So two starts on one machine never share a folder. The id names a folder and is no secret, so it needs uniqueness, not unpredictability, and the store gains no dependency.
- Instead of: the member id, which the SDK cannot give before pm adds the member (NEX-259); an id from the role and ticket, such as `coder-nex-100`, which two sessions on one ticket would share; or a new random-number crate, which `Cargo.toml` would have to take on.
- Topics: sessions, store, storage
