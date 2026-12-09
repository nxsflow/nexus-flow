# 2026-12-09 · NXS-189 · The migrate refusals the owner has not coded wait in one place each

- Decided by: coder on NXS-189
- Why: three refusals of `nxs migrate` have no public code yet: a run of the workspace that stopped on another replica (NXS-391), a decision file RFC 0003 would not take (NXS-392), and a repository with decision files and no v1 workspace, for which RFC 0008 has no run (NXS-393). That last refusal is raised in one place, where a run of the files alone would start once the owner decides one. Each code is one constant in `nexus_flow_migrate::pending`, `None` until the owner answers, so the answer is a change of one line. Until then the refusal prints as `validation` with its message, and every other refusal prints RFC 0008's code.
- Instead of: shipping the codes pm recommends before the owner decides them; refusing decision files without a workspace with `nothing_to_migrate`, which RFC 0008 gives only when both are missing.
- Topics: migration, error-codes, cli
