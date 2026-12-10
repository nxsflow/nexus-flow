# 2026-12-10 · NXS-426 · nexus-flow writes a copy of GENESIS into the repository space, and the file stays the truth

- Decided by: Carsten (2026-12-10, asked whether manufakt.io reads GENESIS from GitHub or nexus-flow writes a copy into the space: "Ja" to the copy)
- Why: the owner wants to see this project in app.manufakt.io, GENESIS included, and manufakt.io reads what the seam serves from the space. The file in git stays the truth and keeps the owner's review through PRs and CODEOWNERS, as NEX-14 decided; NEX-14 already foresaw such a mirror. RFC 0004 designs the copy in NXS-426.
- Instead of: manufakt.io reading GENESIS.md from GitHub, which would give the app a second source beside the space and a GitHub dependency for one view.
- Topics: genesis, nocentraldb, manufakt, storage
