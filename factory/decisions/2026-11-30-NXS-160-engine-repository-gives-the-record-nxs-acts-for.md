# 2026-11-30 · NXS-160 · `Engine::repository` gives the record `nxs` acts for, and every request call takes a `Repository`

- Decided by: coder on NXS-160
- Why: RFC 0009 has every seam call that acts for a side take the repository it acts for, which `nxs` reads from `nexus-flow.toml` and manufakt.io lets the person choose. The calls take a `Repository` as `Engine::repositories` lists it, matched by its `space`, which names one repository even while two records share a name. `nxs` reaches `nexus-flow.toml` only through the seam, so `Engine::repository` gives the record whose `space` the checkout's file names, and fails with `validation`, naming `nxs space join-coordination`, when the space holds none.
- Instead of: the repository's name, which two records can hold until one is renamed; or `nxs` parsing `nexus-flow.toml` itself, beside the store's reader.
- Topics: requests, seam, coordination, v2
