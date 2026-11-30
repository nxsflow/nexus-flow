# 2026-11-30 · NXS-160 · A thread entry's `at` is to the microsecond, and requests of one instant list by key

- Decided by: coder on NXS-160
- Why: `byRequest` orders a thread by `at` as text, so `at` is RFC 3339 UTC to the microsecond, as a ticket note's `createdAt` is, and the entries of one second keep the order they were written in; entries of one instant fall back to object-id order. A request's `openedAt` and `statusAt` are to the second, as a goal's `statusAt` is, and `nxs request list` orders requests that serve a goal in focus first, then by `openedAt`, then by key, then by object id, so requests opened in one second list in the order their keys were minted.
- Instead of: `at` to the second, which leaves the entries of one second in object-id order, not the order written.
- Topics: requests, store, v2
