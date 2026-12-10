# 2026-11-30 · NXS-278 · The move syncs the migration member through a relay of its own on loopback

- Decided by: Carsten (on NXS-278, 2026-11-30)
- Why: NoCentralDB gives a member added in the same process its copy of a space only through a relay, and signs only as a database's own member (checked against v0.2.0-beta.1). A relay on loopback inside `nxs migrate`, from `ncdb-relay-server`, keeps both "never waits for the network" and "every change is signed by the migration member".
- Instead of: syncing through the device's usual relay; waiting for an in-process space transfer NoCentralDB does not plan; the device writing the move's changes itself.
- Topics: migration, nocentraldb, sync
