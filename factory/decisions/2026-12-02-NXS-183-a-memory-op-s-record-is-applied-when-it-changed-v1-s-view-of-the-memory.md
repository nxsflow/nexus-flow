# 2026-12-02 · NXS-183 · A memory op's record is applied when it changed v1's view of the memory

- Decided by: coder on NXS-183
- Why: RFC 0008 replays each memory op as a change that writes only its migration record, and writes the memory's decision once every op is replayed, but leaves the record's `outcome` open for a memory op. The replay folds the op with v1's fact reducer and compares v1's row for the memory before and after: `applied` when the row changed, `noEffect` when it did not, as for a flow op that lost to a concurrent write. v1's own migration mark (`nxm:migration`) folds into no row, so it is `noEffect`. A forgotten memory's ops keep the outcome they had when they were replayed, since whether a memory ends forgotten is known only after the last op.
- Instead of: `dropped` for every memory op, which RFC 0008 keeps for what has no field in v2 although a memory's text reaches its decision; or a second pass that rewrites the records of a forgotten memory's ops, which the records' write-once rule forbids.
- Topics: migration, decisions
