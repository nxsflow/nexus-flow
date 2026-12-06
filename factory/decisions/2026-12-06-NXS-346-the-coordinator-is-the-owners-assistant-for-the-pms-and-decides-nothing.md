# 2026-12-06 · NXS-346 · The coordinator is the owner's assistant for the pms and decides nothing

- Decided by: Carsten, directly to the coordinator on 2026-12-06, reported to pm by the coordinator; the same decision as the one recorded on NXS-346
- Why: the coordinator's role has to survive restarts and compaction, so it is written down as a role file, `factory/roles/coordinator.md`, like pm's and the coding agent's
- Instead of: keeping the coordinator's role only in its own session
- Topics: factory, pm

The coordinator keeps the owner's queue of what the pms bring to the owner, ranked and timed to the owner's working windows. It does not validate owner decisions a pm reports: what a pm says the owner decided counts, wherever the owner said it. It prescribes nothing to a pm.
