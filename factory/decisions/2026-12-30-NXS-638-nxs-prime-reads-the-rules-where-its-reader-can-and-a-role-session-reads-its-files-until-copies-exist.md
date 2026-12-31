# 2026-12-30 · NXS-638 · `nxs prime` reads the rules where its reader can, and a role session reads its files until copies exist

- Decided by: coder on NXS-638, agreed by pm for the role sessions, the goals' source and the JSON keys
- Why: RFC 0013 has pm read its rules from the factory space and a role session read the copies pm writes, and has a repository whose factory space holds no FACTORY read the files until the switch. The copies come with `nxs factory copies` (NXS-639), so in the meantime:
  - The source is chosen per reader. A member that holds the repository's factory space reads its role, FACTORY, CONFIG and GENESIS there once that space holds a FACTORY. Every other reader reads the working tree's `factory/` files, a role session included, even when the factory space holds a FACTORY. Each part says which source it read, so the owner can compare what pm and a coder get.
  - GENESIS moves into the factory space only with `nxs factory import`. Until then a reader of the space reads the repository space's GENESIS, with `source: "repository_space"`, as `Engine::genesis` does.
  - The goals come from one source per reader, never a mix: `factory/GOALS.md` with the files, and the goal records `nxs goal list` reads with the space.
  - The files are read from the working tree, as `nxs prime` read them before, not from the base branch.
  - A text whose source holds none is said per part, `text: null`, and `nxs prime` still succeeds.
  - A version is computed the same way from either source. Rich text keeps a table's cells but not the padding a file gives its columns, so a text with a padded table reads the same from the space, unpadded, under another version.
  - Until outlines of a text exist (NXS-638 part 2), `outline` is taken for the goals only, and the goals read from the files print the pointer for it.
  - The JSON keys change as the RFC says, with the change fragment naming each renamed or dropped key.
- Instead of: a role session reading the factory space's texts through pm's membership, which it does not have; printing nothing for a role session until NXS-639, which would leave the owner nothing to compare; mixing goals from the file and the records.
- Topics: factory, prime
