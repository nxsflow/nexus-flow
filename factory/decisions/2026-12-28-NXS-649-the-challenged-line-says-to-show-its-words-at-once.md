# 2026-12-28 · NXS-649 · The challenged line says to show its words at once

- Decided by: coder on NXS-649
- Why: in the owner's test of RFC 0012's step 6, the session showed the two words only when asked, because `challenged` was a bare JSON line. The line now carries `next`, the sentence to show (both positions with their words, now, unasked, only to this person in this conversation), as RFC 0011's `confirm` line already does, so the agent reads the instruction in the same line as the words; a person in a terminal sees that sentence alone, and the shipped `roles/pm.md` says the same.
- Instead of: leaving the line as data and relying only on pm's instructions, which a session reading its background task may not have in view when the line arrives; printing a second line beside the JSON one, which makes one event two.
- Topics: pairing, cli
