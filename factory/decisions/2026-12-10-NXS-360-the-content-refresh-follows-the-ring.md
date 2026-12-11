# 2026-12-10 · NXS-360 · The content refresh follows the ring

- Decided by: coder on NXS-360
- Why: `publish-content.yml` previews the beta ring on staging and shows the stable ring on prod. A beta refreshes the staging content as before (`refresh-staging-content`, now only for a beta tag). The public content used to refresh when the owner merged `promote.yml`'s feed PR, a push to `main` that touched `release-notes.json`; the commit-back PR touches `release-notes/index.json` instead, so a stable dispatches `publish-content.yml` with `env=prod` from `release.yml` (`refresh-prod-content`), strictly after the publish and never on a dry run or a beta.
- Instead of: refreshing staging after a stable too, or leaving the prod content to the next unrelated push.
- Topics: release, content
