# 2026-12-11 · NXS-437 · The website content follows the commit-back merge

- Decided by: coder on NXS-437
- Why: The website changelog is assembled from `release-notes/` on `main` (NXS-435), and a release reaches `main` only when the owner merges its commit-back PR. `release.yml`'s `refresh-staging-content` and `refresh-prod-content` ran before that merge, so staging showed the beta before the last one and prod's refresh published the old changelog. A push to `main` now runs `publish-content.yml` once per env, staging (beta ring) and prod (stable ring), as a matrix with `fail-fast: false`; a dispatch still publishes the one env it names. The merge is a person's push, so its trigger fires; `release.yml` dispatches no content publish.
- Instead of: keeping the refresh jobs and making them wait for the merge, or publishing staging from the release tag instead of from `main`.
- Topics: release, content, ci
- Supersedes: 2026-12-10-NXS-360-the-content-refresh-follows-the-ring.md
