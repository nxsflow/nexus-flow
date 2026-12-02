# 2026-12-02 · NXS-301 · The migration member writes the move through the run's relay

- Decided by: coder on NXS-301, after the owner's answer on NXS-278
- Why: `store::migration::run::begin` starts the run's relay, opens the device's database on it instead of the relay its settings name, creates the migration member, waits until the relay has confirmed the device's changes and the member holds the repository space, and writes the run's `migrationRun` as the member. The replay writes through `Run::writer`, the member's database, so every change of the move is signed by the migration member. `Run::end` waits until the relay has confirmed the member's changes and the device holds as many of the run's records as the member wrote, removes the member and stops the relay. The device never reaches its usual relay during the run, and the run records no sync in `device.toml`, since that relay never saw the changes. A wait longer than two minutes ends in `TimedOut`, since both members are in the process.
- Instead of: the device writing the move, or the member staying idle as NXS-179 left it; counting the device caught up once it is not behind, which can pass before it has heard of the member's last change.
- Topics: migration, members, sync, relay
- Supersedes: 2026-11-30-NXS-179-the-migration-member-is-created-and-removed-and-writes-nothing-until-nxs-278.md
