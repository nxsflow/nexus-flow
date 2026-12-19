# 2026-12-19 · NXS-583 · The sign-in's key store item is named by stage and data directory

- Decided by: coder on NXS-583
- Why: a second data directory signed in to one stage must keep its own refresh token, and a machine signed in before must not move: the platform's default data directory keeps the account `manufaktio-<stage>`, any other uses `manufaktio-<stage>-<hash>`, `<hash>` the first eight hex digits of the SHA-256 of its canonical path (the deepest existing ancestor resolved by the file system, the rest by its names, so the name is the same before the directory exists and after); a data directory is the default one when its canonical path equals that of the directory the platform's rule gives without `NXS_DATA_DIR`.
- Instead of: renaming the default directory's item too, which would sign every machine out or need a move; or keeping the item per stage and refusing a second data directory's sign-in.
- Topics: sync, key-store
