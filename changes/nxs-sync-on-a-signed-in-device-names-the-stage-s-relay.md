---
type: fix
tickets: [NXS-549]
introduced: 0.702.0-alpha.5
---
`nxs sync` on a device signed in to manufakt.io now names the stage's relay instead of saying the device is an island.

## Symptom
A plain `nxs sync` printed "island — no relay set" and "relay none", and its JSON had `"relay": null`, although it had just synced through the stage's relay.

## When
On a device signed in to a manufakt.io stage that has no relay of its own set. `nxs sync --status` showed the stage's relay correctly.

## Cause
Only `nxs sync --status` filled in the stage's relay; the sync itself reported the device's own relay setting, which is empty on such a device.

## Fix
`nxs sync` reports the relay of the stage the device signed in to, as `nxs sync --status` does.
