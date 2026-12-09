# 2026-12-08 · NXS-188 · An undo finds the run's decisions and others' changes by writer

- Decided by: coder on NXS-188
- Why: until NoCentralDB says who signed a change (R6), the writer fields are what the space holds: the run's decisions are those in force whose `author` is the run's migration member or a migration member with its tag, which a carried-on run passes on; a deleted ticket counts as changed by another member when its or its notes', work links' or references' `createdBy` or `updatedBy` is neither a `v1:` author nor a member whose role record says `migration`
- Instead of: a link from each migration record to the decision it wrote, which RFC 0008's record fields do not hold, and re-deriving the decisions from the v1 data and the decision files, which a later catch-up or a changed file would no longer match
- Topics: migration
