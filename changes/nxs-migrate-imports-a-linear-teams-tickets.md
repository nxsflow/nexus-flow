---
type: feature
tickets: [NXS-427]
facade: changed
---
`nxs migrate --from-linear <snapshot> --tag <tag>` imports a Linear team's tickets into the repository space, and `--check` reports what it would write without writing anything.

## Problem
A team whose tickets live in Linear had no way to bring them into its repository space: a ticket had to be written again by hand, with no record of its Linear identifier, state, relations or comments.

## Use
Write a snapshot of the team with `cargo xtask linear-export --team NXS --out nxs.json`, where a key reaches `api.linear.app`: in a cloud session whose proxy adds it, or on a device with the key in `LINEAR_API_KEY`. The export only reads. Never commit the snapshot: it holds every ticket's text. Then, on a device that is an admin of the repository space, run `nxs migrate --from-linear nxs.json --tag nx --check` to see every ticket with its key, type, status and priority, what the report lists for you to look at, and what cannot be carried. `nxs migrate --from-linear nxs.json --tag nx` imports it.

Each ticket gets the key `<tag>.<Linear number>` (`NXS-427` becomes `nx.427`), keeps its Linear identifier, and starts with a note that names it. It is written with its status, priority, labels, parent, relations and comments. Running the import again adds only what is new and changes nothing it wrote before. The library seam adds `Engine::migrate_linear` and `Engine::migrate_linear_check`.
