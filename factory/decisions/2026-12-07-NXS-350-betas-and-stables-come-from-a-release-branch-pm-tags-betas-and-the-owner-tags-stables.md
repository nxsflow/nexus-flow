# 2026-12-07 · NXS-350 · Betas and stables come from a release branch; pm tags betas and the owner tags stables

- Decided by: Carsten
- Why: As at NoCentralDB and nexflow.it (NEX-436): `main` keeps producing alphas, and `release/X.Y` stabilises a minor line, so a stable holds exactly the product code of its last beta. After the owner's approval of a beta package, pm merges the notes, cuts the branch and sets the beta tag. The owner sets the stable tag, after confirming the stable notes pm drafted as an artifact.
- Instead of: tagging betas and stables directly on `main`, or the owner setting both tags.
- Topics: release, branching
