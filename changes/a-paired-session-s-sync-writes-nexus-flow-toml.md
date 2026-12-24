---
type: feature
tickets: [NXS-623]
facade: changed
---
A pm session that `nxs session request-pairing` paired on manufakt.io's page now writes
`nexus-flow.toml` with its next `nxs sync`, and `nxs session request-pairing` takes `--stage`.

## Problem
After a cloud session was paired into a project that is on none of the person's computers, its
checkout still had no `nexus-flow.toml`, so `nxs sync` stopped with `no_workspace` and the session
could not work in the space the page had added it to. A session that should sign in to manufakt.io's
staging stage also needed a `nexus-flow.toml` that held only `[sync] stage`.

## Use
Run `nxs sync` as the session (`NXS_SESSION`) once `nxs session request-pairing` printed `paired`.
In a checkout without `nexus-flow.toml` it finds the space the page added the session to by the
checkout's origin, writes `nexus-flow.toml` naming it, with `[sync] stage` (the stage the session
signed in to) and `[sync] account` (the account it joined), installs the factory and the `nxs prime`
line as `nxs init` does, and syncs, without asking anything. Its JSON carries `"setup": {"space":
{"id": "<space id>", "how": "found"}}`; commit the files. A session that holds no space of the
origin stops with `not_found`, one that holds several with `conflict`, and neither writes a file.
`nxs session request-pairing --stage staging` signs the session in at that stage, so the link opens
`app.staging.manufakt.io` and the written file names `staging`; the stage must be one the build
offers, as for `nxs sync --stage`, and one that differs from the stage `nexus-flow.toml` names or
the session is signed in to stops with `conflict`. Without `--stage` the stage comes from
`nexus-flow.toml`, else `prod`, as before.
