# 2026-12-13 · NXS-467 · The guide's golden test gives the device the tag ka, so a page names its tickets and goals by key

- Decided by: coder on NXS-467
- Why: `nxs init` and `nxs space create-coordination` give the device's member a free tag picked from its random member id, so the first ticket of a page is `kn.1` in one run and `sx.1` in the next, and a later command cannot name it. After each of those two commands succeeds, the test runs `nxs member list --json` and `nxs member retag <member> ka`, as a developer could, without showing them on the page; the keys a page shows are then `ka.1`, `ka.2` and on, in both spaces.
- Instead of: a capture syntax in the console blocks, which a reader would see and could not type; or pages that name no ticket after creating it, which cannot show `update`, `close` or `ref` at all.
- Topics: docs, testing, v2
