# 2026-11-29 · NEX-144 · Coordination keys read the goals through byStatus once per status

- Decided by: coder on NEX-144
- Why: RFC 0005 mints a goal's key as the highest number among the goal and request keys with the member's tag, plus one, but NoCentralDB 0.1.0-beta.1 runs a query only with the index's whole equality prefix fixed, and the goals have only `byStatus` and `byKey`, both `equal: 1`. So the store's `coordination_keys::mint` reads `byStatus` once for each of the five statuses and takes the highest number of its tag; it shares the ticket key's tag and freed-tag checks (`mint_among`). A goal without a status, which only a client other than `nxs` writes, is not counted. No model change, and no command or seam symbol names the index.
- Instead of: a new index on `goalsGoal` that fixes nothing, a model change for a read the RFC's indexes already serve; or probing `byKey` for `cb.1`, `cb.2`, … until the first gap, which mints a key again after a gap another client leaves.
- Topics: goals, coordination, model, store, v2
