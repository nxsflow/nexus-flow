# 2026-11-30 · NXS-225 · An ad-hoc space accepts spaceMember records, and pm writes the session's

- Decided by: Carsten (on NXS-225, 2026-11-30)
- Why: RFC 0001 puts `spaceMember` in each space nexus-flow uses; allowing it in ad-hoc spaces is one additive line, and the space then names the session's role itself.
- Instead of: keeping ad-hoc spaces to copies of requests only and reading the session's role from the repository space.
- Topics: spaces, members, requests
- Supersedes: 2026-11-23-NEX-95-space-member-records-go-into-repository-and-coordination-spaces-not-ad-hoc-ones.md
