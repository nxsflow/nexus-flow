# 2026-12-23 · NXS-578 · A wrong word is counted on the request object and named from NoCentralDB's message

- Decided by: coder on NXS-578
- Why: RFC 0012 has `wrong-word` carry the word's position and the tries left, never a word. NoCentralDB 0.7.0-alpha.15 rejects a wrong answer with `InvalidValue` and a message that names the word only as "first" or "second", and counts the wrong answers in its own SQLite file without giving the count. So the store's `challenge::Answering` keeps the positions its `challenge()` drew, reads "first" or "second" from the message to name the position (none when the message names neither), and counts the wrong answers given through the same object: tries left are 3 minus that count, at least 1, since the third wrong pair comes back as `PairingDeclined` instead. Only the object that challenged a request may answer it, so the count is the request's while the process lives; after a restart NoCentralDB's count may be higher than the one shown.
- Instead of: leaving the position and the tries out, which the page's constraint 4 asks for; parsing a number from the message, which names none.
- Topics: pairing, nocentraldb, browser
