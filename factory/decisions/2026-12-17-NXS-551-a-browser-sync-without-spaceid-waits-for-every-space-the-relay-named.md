# 2026-12-17 · NXS-551 · A browser sync without spaceId waits for every space the relay named, and one with spaceId still waits for that space

- Decided by: coder on NXS-551
- Why: the database syncs every space through one relay anyway, so the page needs one wait for all of them; it ends once the connection is up (the relay's welcome names every space of the member), no space is still being joined, and none of the spaces a page reads is behind, and a space the member was removed from is not waited for. `spaceId` stays, and optional, so manufakt.io's calls keep working and a page can still wait for one space whose membership has not arrived yet, which a wait for every space cannot name.
- Instead of: a `spaceIds` list that the page must know before the relay tells it, or one engine per space, which a persistent database, held by one engine at a time, cannot give.
- Topics: browser, sync
