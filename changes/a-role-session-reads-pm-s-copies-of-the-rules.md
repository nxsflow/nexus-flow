---
type: feature
tickets: [NXS-638]
facade: changed
---
A role session's `nxs prime` reads its role, FACTORY, CONFIG and GENESIS from the copies pm writes into the session's ad-hoc space.

## Problem
A role session, such as a coder, is no member of the repository's factory space, so it cannot read the rules there. Until now it read the `factory/` files of its working tree, which can lag behind the rules people change in manufakt.io.

## Use
Nothing to do in the session. Once pm has written a copy of FACTORY into the session's ad-hoc space, `nxs prime` reads each part from the newest copy of it. `role_source` and each part's `source` read `ad_hoc_copy`, and the version is the copied text's. A part pm has not copied is reported as missing, and `nxs prime` still exits 0. Until pm writes copies (`nxs factory copies --refresh`), the session reads its files as before.

On the library seam, `RuleSource` gains `AdHocCopy`.
