# 2026-12-25 · NXS-635 · Every role and every change of a factory space is listed whole, by a second index

- Decided by: coder on NXS-635, agreed by pm
- Why: RFC 0013 gives `factoryRole` the one index `byName` and `factoryChange` the one index `byTarget`, each with an equality prefix, and NoCentralDB answers a query on such an index only for a given name or target. Nothing could then list every role or every change of a factory space without knowing them first: `nxs factory list` (NXS-637) needs every part, and the sign-in's check that a space holds only what `nxs init` wrote counts every collection through an index that lists it whole. The model adds `factoryRole.byCreatedAt` (`createdAt`) and `factoryChange.byAt` (`at`), both in the space, an additive change. `byName` and `byTarget` still find a role and a part's history as the RFC says; the new indexes only list. pm carries the one-line amendment of RFC 0013 to the owner.
- Instead of: listing roles from a record elsewhere, such as the role files, which the RFC dissolves; leaving the gap, so that a role written into a factory space before the sign-in would move with a space taken for fresh.
- Topics: model, factory
