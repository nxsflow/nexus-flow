# 2026-11-29 · NEX-120 · A page token names the digest of the list it was cut from

- Decided by: coder on NEX-120
- Why: RFC 0001 says a cache under `derived/<member id>/` changes no answer when deleted, and NoCentralDB offers no database version to key one by. A token is `<digest>.<position>`, the digest (64-bit FNV-1a) taken over the query's filters and order and the object ids of the whole list, in order; it answers only while the list is still that list, so no page skips or repeats a ticket, and otherwise the first page of the list as it is now answers with `restarted: true`, as v1's stale token did. The cache under `derived/<member id>/pages/` keeps the list each token was handed out for, at most 64, and a token is checked against it when it is there and against its digest when it is not, so deleting the cache changes no answer. A list that changes between two pages restarts, also where the change touches no ticket of the pages already read.
- Instead of: v1's snapshot, which serves the later pages from the cached list even after a ticket outside them changed, so the answer would differ once the cache is deleted.
- Topics: tickets, derived-state, v2
