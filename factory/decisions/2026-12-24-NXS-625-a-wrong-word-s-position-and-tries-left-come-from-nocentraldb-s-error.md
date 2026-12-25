# 2026-12-24 · NXS-625 · A wrong word's position and tries left come from NoCentralDB's error

- Decided by: coder on NXS-625
- Why: NoCentralDB 0.7.0-beta.1 sets `Error::position` (the first or second typed word, 1 or 2) and `Error::tries_left` on the `InvalidValue` of a wrong word, and on no other error (NOC-1039). The store's `challenge::Answering` turns the position into the word's position among the 32 words from the positions its `challenge()` drew, and takes the tries left as NoCentralDB counts them in its own file, so the count holds across a restart. A wrong word is told from a refused space by `position` being set, not by its message. The message a person reads is "word 17 does not match; 2 of 3 tries left, and the request stays open", the same in `nxs member requests`, the browser package and the store's errors; NoCentralDB's message is shown only where the position is unknown.
- Instead of: reading "first" or "second" from NoCentralDB's message and counting the wrong answers on the request object, which NXS-578 did while NoCentralDB gave neither; showing "first" or "second" word, which makes the person count from the positions the screen showed.
- Topics: pairing, nocentraldb, browser
- Supersedes: 2026-12-23-NXS-578-a-wrong-word-is-counted-on-the-request-object-and-named-from-nocentraldb-s-message.md
