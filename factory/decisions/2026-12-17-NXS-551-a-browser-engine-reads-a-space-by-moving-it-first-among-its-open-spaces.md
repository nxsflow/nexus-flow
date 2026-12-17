# 2026-12-17 · NXS-551 · A browser engine reads a space by moving it first among its open spaces, and names a repository space by a held coordination space's record

- Decided by: coder on NXS-551
- Why: every read of the store takes the repository space as the first open space, so `Engine::read_space` opens the space by id and moves it first, and the reads (tickets, members, rank) answer from it unchanged. NoCentralDB keeps no name for a space, so `spaces()` names a repository space by the `requestsRepository` record that a coordination space the database holds keeps for it (the first such space in id order, a record not `left`), and gives no name to any other space.
- Instead of: a space argument on every read of the store, which touches each ticket read for one caller; or a name kept per space in the browser, which another device could not see.
- Topics: browser, store
