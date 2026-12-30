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

`nxs factory show <part>` in such a session reads the newest copy too, so the command `nxs prime` points to works there. Its JSON gains `source`, which is `factory_space` or `ad_hoc_copy`. A part without a copy fails with `factory_copy_missing`. A copy holds no history, so `--at` with an earlier version fails with `factory_version_missing`.

On the library seam, `RuleSource` gains `AdHocCopy`, `FactoryText` (`Shown`) gains `source`, and the factory's read error gains `CopyMissing`.
