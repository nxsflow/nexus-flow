# 2026-12-15 · NXS-522 · A browser engine's spaces name the relay the page gave sync

- Decided by: coder on NXS-522
- Why: the SDK syncs every space of a database through one relay, which the page gives as a URL plus a token function; the database stores neither, so `spaces()` answers the URL the page last gave `sync`, without the token (a credential that is never echoed back), and `null` before a sync. Only spaces of nexus-flow's model the member belongs to are listed, since the account space, a space still joining and a removed one are nothing a page can read.
- Instead of: storing a relay URL per space in the database, or listing every space the SDK lists
- Topics: browser, sync
