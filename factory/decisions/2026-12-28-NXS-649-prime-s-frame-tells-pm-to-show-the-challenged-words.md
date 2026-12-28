# 2026-12-28 · NXS-649 · Prime's frame text tells pm to show the challenged words at once

- Decided by: coder on NXS-649
- Why: a pm session waiting to be paired has no role record, so `nxs prime` gives it no role block; the only prime text it reads is the frame's usage text, which RFC 0001 owns verbatim. The instruction to show the `challenged` words at once, unasked, and only to the person it is talking with therefore goes there, in RFC 0001's fence and the binary together.
- Instead of: a prime part only for an agent session waiting to be paired, a new key in `nxs prime` that RFC 0003 would have to design; no prime text at all, leaving the instruction to the `challenged` line and the shipped pm role.
- Topics: pairing, prime
