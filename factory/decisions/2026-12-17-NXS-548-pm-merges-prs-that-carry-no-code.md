# 2026-12-17 · NXS-548 · pm merges PRs that carry no code

- Decided by: Carsten (2026-12-17, in a comment on the daily note, on its point that pm could merge the docs, goal and release-note PRs itself: "Kannst du das bitte umsetzen?").
- Why: on 2026-12-16 every PR waited for the owner's merge. PRs without code waited a median of 7 minutes from green to merge, release notes up to 6 h 29 min overnight. They change no behaviour, and their checks still run. pm now merges a PR whose every changed path lies in `docs/` outside `docs/rfc/`, in `factory/decisions/` or in `release-notes/`, once its checks are green, and lists it in the daily note.
- Instead of: every such PR waiting for the owner; also letting pm merge PRs that change goals, the factory's rules or CI, which `.github/CODEOWNERS` keeps with the owner and which stay with him.
- Topics: factory, merge-rule, process
