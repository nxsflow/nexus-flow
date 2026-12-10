# 2026-12-07 · NXS-342 · A session's sync waits for the spaces it holds beside the open ones

- Decided by: coder on NXS-342
- Why: a session's ad-hoc space is not one of the spaces `nexus-flow.toml` names, so `nxs sync` run as a session also waits until every other space its database lists of nexus-flow's model is held, its first sync complete and nothing behind; otherwise the sync that follows `nxs member add` could end before the session holds its role record, and `nxs prime` would print no role block. A device's sync is unchanged.
- Instead of: opening the ad-hoc space beside the repository space in every command, which every reader of the open spaces would then see; waiting for every listed space on a device too, which holds the spaces of other repositories.
- Topics: sync, sessions
