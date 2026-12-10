# 2026-12-07 · NXS-350 · 0.700 starts as an alpha, and the CLI updates only on beta or stable

- Decided by: Carsten
- Why: For now v2 is released as alphas only, `0.700.0-alpha.N` from each merge. A beta follows when the owner confirms one. A user picks an update channel in the local CLI, beta or stable, so `nxs self-update` never offers an alpha, and v2's `nxs` carries v1's `self-update --channel` (NXS-355).
- Instead of: releasing 0.700.0 as a stable release straight away.
- Topics: release, self-update
