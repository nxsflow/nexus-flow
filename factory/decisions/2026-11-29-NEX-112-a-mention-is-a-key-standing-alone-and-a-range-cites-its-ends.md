# 2026-11-29 · NEX-112 · A mention is a key standing alone, and a range cites its ends

- Decided by: coder on NEX-112
- Why: RFC 0002 says a mention is a token `<tag>.<number>` "standing alone as a word", without the rule. `nxs` reads it as a commit title's key (NEX-118): the character before it is no ASCII letter, digit, `_` or `.`, the one after it no ASCII letter, digit or `_`, and the number has no leading zero, so `zy.3.` at the end of a sentence and `(zy.2)` cite, while `xka.1`, `a.ka.1`, `ka.06` and `ka.7x` do not. A range such as `ka.13..ka.23` cites its two ends, the keys the text writes, and nothing between them: a mention records a ticket the text cites, and a title's range stands for a run of commits, which a description does not.
- Instead of: a rule of its own for texts, which would make one key count in a title and not in a description; or citing every key in a range, which links tickets the text never names.
- Topics: tickets, mentions, v2
