# 2026-11-30 · NXS-222 · CI builds over a scratch copy of the base lock until ncdb checks one lock against another

- Decided by: Carsten (on NXS-222, 2026-11-30)
- Why: `ncdb model check` at 0.1.0-beta.1 also fails when the base lock is out of date, so it would fail every PR that adds a field. `ncdb model build` over a scratch copy of the base lock applies the same additivity rule. RFC 0001 now says what CI does, and nexus-flow asks NoCentralDB for a check of one lock against another.
- Instead of: only rewording the RFC and asking NoCentralDB for nothing; leaving the RFC's sentence and CI as they were.
- Topics: model, ci, nocentraldb
