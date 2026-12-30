# 2026-12-30 · NXS-638 · A role session reads the copies once its ad-hoc space holds a copy of FACTORY

- Decided by: coder on NXS-638
- Why: RFC 0013 has a role session read the copies pm writes into its role's ad-hoc space. It does not say when a session switches from its files to the copies, or what a missing copy means. Taken as the factory space is taken:
  - The session reads the copies once its own ad-hoc space (the one where it is a reader and has its role record) holds a copy of `factory`. Then every part comes from the copies: the role, FACTORY, CONFIG and GENESIS, each the newest copy of its target by `copiedAt`. A part without a copy is missing (`role_missing` for the role). It is never filled in from the files, so a session's rules come from one source.
  - Without a copy of FACTORY, the session reads its files, as before.
  - Each part's version is the copy's `version`, the factory space's version of the copied text.
  - `nxs factory show <part>` follows the same lookup, so the command `nxs prime` points to works in the session. A part without a copy is `factory_copy_missing`. A copy holds no history, so an earlier version is `factory_version_missing`. History and proposals stay with the factory space (NXS-639).
- Instead of: choosing per part between a copy and a file, which would mix rules of two versions in one prime; switching on the role's copy, which would leave FACTORY to the files when pm copied the role first.
- Topics: factory, prime
