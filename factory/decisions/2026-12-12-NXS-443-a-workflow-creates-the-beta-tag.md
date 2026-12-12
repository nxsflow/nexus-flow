# 2026-12-12 · NXS-443 · A workflow creates the beta tag, and pm dispatches it

- Decided by: Carsten (2026-12-12, on NXS-443: "Option 1")
- Why: a cloud pm session cannot create a beta tag: its git proxy refuses the tag push and the REST call alike, and the owner's own push is refused by the ruleset "beta tags: only release-agents create" (NXS-433). Now pm dispatches `tag-beta.yml` with the version and the commit after the owner approved the beta's package; the workflow checks the tag, creates it and runs `release.yml` for it. The owner's approval on the package's ticket stays the gate, and no step moves to the owner. The workflow creates the tag with `GITHUB_TOKEN`, so the ruleset "beta tags: only release-agents create" takes the GitHub Actions app as a bypass actor beside the team `release-agents`; the owner makes that change.
- Instead of: the owner tagging each beta from a device with git, with the owner as a bypass actor (option 2); or a proxy that lets the pm session push `refs/tags/v*-beta.*` (option 3).
- Topics: release, tags, rulesets, github
