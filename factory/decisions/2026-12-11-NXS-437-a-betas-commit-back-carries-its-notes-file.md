# 2026-12-11 · NXS-437 · A beta's commit-back carries its notes file

- Decided by: coder on NXS-437
- Why: A patch version's `release-notes/X.Y.Z.md` lives only on `release/X.Y` until its stable, so the index entry a beta's commit-back added had no notes on `main`, and the website listed it without items. `cargo xtask commit-back` now writes the notes as they stand at the tag for a beta too, only when `main`'s copy differs (a later beta whose notes changed on the branch brings `main` up to them), and refuses a tag without the file. The rule that every index entry has its notes file on `main` stays as it is.
- Instead of: letting the index test and the assembler accept a missing notes file by rule, which would publish a beta with an empty changelog entry.
- Topics: release, content
