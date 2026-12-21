---
type: feature
tickets: [NXS-588]
facade: changed
---
The sync setup of `nxs sync` now writes your account into `nexus-flow.toml` as `[sync] account`, the way it writes `[sync] stage`, so you no longer copy it there by hand before an agent session pairs.

## Problem
An agent session joins only the account `nexus-flow.toml` names in `[sync] account`, but nothing wrote that key: you copied the identity from `nxs account identity` into the file yourself.

## Use
Run `nxs sync` in a terminal on a device with nothing set up for sync. Once the device is in your account and the file names no account, the setup adds `[sync] account` with your account's identity and says `nexus-flow.toml names your account: commit it`. Commit the file. A file that already names your account stays as it was. A file that names another account is never overwritten: the setup stops with `conflict`, leaves the file as it was, and says how to replace the key yourself.

Older `nxs` builds refuse a `nexus-flow.toml` that holds `[sync] account` as a key they do not know, so once the file is committed, every device of the repository updates `nxs`.

For library users, `write_repository_account` writes the key from the account the device's own database holds and answers with `RepositoryAccount`: `Written`, `Same`, `Other` or `NoAccount`.
