# 2026-12-09 · NXS-395 · Alphas are not notarized

- Decided by: Carsten
- Why: An alpha is served by no update channel; `gh release download` and curl set no quarantine flag; notarizing costs runner time and an Apple round trip on every merge. `alpha.yml` keeps the darwin codesign and notarization steps behind its one switch, `ALPHA_DARWIN_SIGNING`, set to `false`. Betas and stables are unchanged.
- Instead of: signing and notarizing darwin binaries on every alpha.
- Topics: release, alpha, macos
