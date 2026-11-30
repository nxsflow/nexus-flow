# 2026-11-30 · NXS-159 · Coordination keys read the requests through byTo once per repository and status

- Decided by: coder on NXS-159
- Why: goals and requests share one numbering per tag in the coordination space (RFC 0009, "Request ids"), so `coordination_keys::KEYED` now holds `requestsRequest` beside `goalsGoal`, and minting reads every request's key. NoCentralDB 0.1.0-beta.1 runs a query only with the index's whole equality prefix fixed, and of RFC 0009's request indexes only `byTo` and `byFrom` reach every request that `nxs` writes; the store reads `byTo` once for each repository record (`requestsRepository.byName`, which fixes nothing) and each of the four statuses. A request without a `to` or a status, which only a client other than `nxs` writes, is not counted, as a goal without a status is not. No model change beyond the RFC's indexes.
- Instead of: a new index on `requestsRequest` that fixes nothing, an index the RFC does not declare; or `byGoal`, which misses every request that serves no goal.
- Topics: requests, goals, coordination, model, store, v2
- Supersedes: 2026-11-29-NEX-144-the-coordination-space-keys-count-the-goals-until-requests-are-declared.md
