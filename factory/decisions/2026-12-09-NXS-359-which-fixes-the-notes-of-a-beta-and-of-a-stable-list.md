# 2026-12-09 · NXS-359 · Which fixes the notes of a beta and of a stable list

- Decided by: coder on NXS-359
- Why: A fragment's `introduced` names only the newest release that shipped the bug, so `draft-notes` decides from it alone. On the beta ring every fix whose `introduced` names a release is listed: a beta follows every release before it. On the stable ring a fix is listed when `introduced` names a stable, or a beta of a line no newer than the previous stable in the index; a beta of a newer line is a bug no stable carried. `introduced: cycle` drops out of both. Security fragments always go under *Fixed bugs*, and deprecations get a line under *New in this version* without a section of their own, since the owner's order names neither.
- Instead of: listing a fix only when `introduced` is not newer than the previous release of the ring, which drops a bug of the last stable from the next beta's notes, because that stable is newer than its own betas.
- Topics: release, release-notes, changelog
