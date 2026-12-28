# 2026-12-28 · NXS-649 · The challenged line says to show its words at once, and prime's frame says so too

- Decided by: coder on NXS-649
- Why: in the owner's test of RFC 0012's step 6, the session showed the two words only when asked, because `challenged` was a bare JSON line. The line now carries `next`, the sentence to show (both positions with their words, now, unasked, only to this person in this conversation), as RFC 0011's `confirm` line already does; a person in a terminal sees that sentence alone. A pm session waiting to be paired has no role record, so `nxs prime` gives it no role block: the only prime text it reads is the frame's usage text, which RFC 0001 owns, so the instruction goes there, in RFC 0001's fence and in the shipped `roles/pm.md`.
- Instead of: a prime part only for an agent session waiting to be paired, a new key in `nxs prime` that RFC 0003 would have to design; the instruction only in the shipped role, which a session pairing through the page has not read from a space yet.
- Topics: pairing, cli, prime
