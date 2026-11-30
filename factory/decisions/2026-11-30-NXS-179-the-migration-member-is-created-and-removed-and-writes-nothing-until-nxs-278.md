# 2026-11-30 · NXS-179 · The migration member is created and removed, and writes nothing until NXS-278

- Decided by: coder on NXS-179; provisional until the owner answers NXS-278
- Why: RFC 0008 has every change of a run signed by the migration member, written from the local copy without waiting for the network. At NoCentralDB 0.1.0-beta.1 a member the device adds holds the space only once it has synced it through a relay, and no call gives a second database a space in the same process. So `store::migration::member` builds the safe subset: the device creates the member, pairs it, adds it with role `migration` and a free tag, and removes it with its folder at the end; nothing writes as it until the owner decides NXS-278, which blocks the replay (NXS-181).
- Instead of: writing the move's changes as the device's own member, or syncing the member through the device's relay before the replay, each of which departs from RFC 0008 without the owner.
- Topics: migration, members, nocentraldb, v2
