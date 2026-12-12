# 2026-12-12 · NXS-427 · Linear's tickets are imported by `nxs migrate --from-linear` from a snapshot that `cargo xtask linear-export` writes, which is never committed

- Decided by: pm
- Why: the import must run on the owner's device, an admin of the real space, which holds no Linear key, while a key reaches `api.linear.app` in a cloud session through its proxy. So the export runs anywhere a key exists (the proxy, or `LINEAR_API_KEY`), reads only, and writes one versioned snapshot file. The import reads only that file, so its dry run is offline and its tests are deterministic. The command reuses `nxs migrate`'s verbs (`--check`, `--md`) and needs no new dependency: nxs, facade, migrate and store already link what it needs. The snapshot holds every ticket's text, so it is never committed. `nxs migrate --help` names both routes.
- Instead of: an xtask that also writes, which would link NoCentralDB into xtask and change Cargo.lock; a hidden `nxs import linear`; a script over `nxs ticket create/note/close`, which cannot set keys, times or authors and cannot close a ticket as done without a work link; and committing the snapshot.
- Topics: tickets, migration, linear, cli
