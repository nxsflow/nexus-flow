# 2026-11-29 · NEX-123 · A branch slug folds Latin letters and drops other letters outside ASCII

- Decided by: coder on NEX-123
- Why: the ticket asks that non-ASCII be folded or dropped deterministically, and git and every shell take ASCII without quoting. A word is a run of letters and digits; any other character separates words. A letter of Latin-1 or Latin Extended-A is folded to the ASCII letters it is written with (`ö` to `o`, `ß` to `ss`, `Æ` to `ae`, `Ł` to `l`), by a table in the store, so the name needs no new dependency and is the same on every device. Any other letter or digit outside ASCII is dropped without splitting its word. The slug is cut to 40 characters on a word boundary, a first word longer than that inside it, as a decision's slug is cut at 60; a title without a word gives the key alone.
- Instead of: Unicode decomposition through a new dependency, which folds more scripts' marks but adds a crate to the store for one command; or dropping every letter outside ASCII, which turns `Größe` into `gre`.
- Topics: tickets, git, output, v2
