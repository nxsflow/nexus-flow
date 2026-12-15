---
type: fix
tickets: [NXS-516]
introduced: 0.701.0-alpha.9
---
`nxs member requests` on a device signed in to manufakt.io now lists and answers pairing requests through the stage's relay, as `nxs sync` syncs through it.

## Symptom
`nxs member requests` failed with `conflict`: "this database syncs with no relay, so it pairs nobody through one", so the person could not accept a pm session's or a new device's pairing.

## When
On a device signed in with `nxs sign-in --stage <stage>` that syncs through the stage's relay and sets no relay of its own, while `nxs sync` on the same device synced fine.

## Cause
`nxs member requests` opened the database without the stage's relay and fetched no relay token, so it saw a database with no relay.

## Fix
`nxs member requests` opens the device's database the way `nxs sync` does: through the signed-in stage's relay, with a relay token from the stage's backend. A session (`NXS_SESSION`) opens as before.
