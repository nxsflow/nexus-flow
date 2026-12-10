# 2026-12-02 · NXS-185 · A v1 id stands alone before a full stop that ends a sentence

- Decided by: coder on NXS-185
- Why: RFC 0008 matches a v1 id in a title "as a token standing alone". A title names `6j6v.pzkb` when the character before it is no ASCII letter, digit, `_` or `.`, and the one after it no ASCII letter, digit or `_`, nor a `.` that one of those follows. So `Close 6j6v.pzkb.` names it, and `a.6j6v.pzkb`, `6j6v.pzkbx` and `6j6v.pzkb.x` do not. The rule is the key's (RFC 0002, "Derived state"), with the `.` after it allowed only where no word goes on. The move and the on-main rule read titles with the same function.
- Instead of: the key's rule unchanged, which lets `6j6v.pzkb.x` name the id; or no `.` after it, which misses a title that ends a sentence with the id.
- Topics: migration, tickets, git
