# 2026-11-28 · NEX-111 · The relation flags repeat, and a dependency cycle is left to the derived cycle flag

- Decided by: coder on NEX-111
- Why: RFC 0002 lists each relation flag once; like `create`'s `--depends-on`, each may repeat, and every key it names must be a ticket of the space, else `key_not_found` and nothing is written. A key or label both added and removed in one call, a ticket named as its own dependency, contribution or mention, and a call that changes nothing are `validation`. Each add and each remove is a write of its own in the one change, so one field takes both. A dependency cycle is not refused: RFC 0002 makes it the derived flag `cycle` and blocks its tickets ("Derived state": "no edge is ever removed for it, as in v1"), and two members can make one by merging edges neither refused.
- Instead of: refusing a cycle at write time as v1's `nxf dep add` did, which would need the graph walk NEX-119 brings and still miss the cycles a merge makes; or one flag per call, which costs one change per edge.
- Topics: tickets, nxs, v2
