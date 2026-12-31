# 2026-12-31 · NXS-691 · pm merges the commit-back PR of a beta and starts its checks with the label `ci`

- Decided by: Carsten (2026-12-31, on the daily note's section about what makes the chain faster: "Kannst du diese Dinge bitte mit Priorität umsetzen?"); the label instead of a key is pm's choice
- Why: the PR that records a published beta on `main` holds only its notes and its index entry, which the owner approved with the beta. It waited for the owner twice: once to start its checks, since a PR opened with `GITHUB_TOKEN` starts none, and once to merge it. A label pm adds is a person's event and starts the checks (tried on the PR of v0.703.0-beta.2), so pm can take both steps. pm merges only when the PR changes nothing outside `release-notes/`.
- Instead of: a GitHub App key for `release.yml`, as the daily note proposed, which would be one more secret for a workflow that runs on tags; or pm merging a stable's PR too, which also deletes the change fragments the stable shipped and stays with the owner.
- Changes: the commit-back PR of a beta in [2026-12-11 · NXS-361](2026-12-11-NXS-361-pm-merges-the-notes-pr-of-an-approved-beta-and-every-other-release-pr-waits-for-the-owner.md) and the step "close and re-open" in [2026-12-10 · NXS-360](2026-12-10-NXS-360-commit-back-opens-a-pull-request-to-main.md).
- Topics: release, merge-gate, github
