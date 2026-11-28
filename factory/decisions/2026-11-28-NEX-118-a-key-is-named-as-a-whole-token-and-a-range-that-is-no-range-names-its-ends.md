# 2026-11-28 · NEX-118 · A key is named as a whole token, and a range that is no range names its ends

- Decided by: coder on NEX-118
- Why: RFC 0002 says a commit "names its key in its title" and that "a range never spans two tags", without the token rule. A title is git's subject (`%s`). A key counts when the character before it is no ASCII letter, digit, `_` or `.`, the one after it no ASCII letter, digit or `_`, and its number has no leading zero, as a key's never has: `ka.420`, `xka.42` and `ka.042` name no `ka.42`, while `ka.42:`, `(ka.42)` and a merge title's `'ka.42-slug'` do. `ka.13..ka.23` names every `ka` key from 13 to 23. A range whose ends have two tags, or whose first number is above its last, names its two ends, which the title does write, and nothing between them.
- Instead of: matching the key as a substring, which reads `ka.420` as `ka.42`; or ignoring a malformed range whole, which drops two keys the title does name.
- Topics: tickets, git, derived-state, v2
