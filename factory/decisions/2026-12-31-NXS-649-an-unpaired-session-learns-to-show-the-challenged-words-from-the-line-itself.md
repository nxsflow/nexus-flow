# 2026-12-31 · NXS-649 · An unpaired session learns to show the challenged words from the line itself

- Decided by: coder on NXS-649
- Why: a pm session waiting to be paired gets no `nxs prime` at all: without `nexus-flow.toml` it is refused with `no_workspace`, and with one it is refused because it holds no space yet. So no prime text reaches it at RFC 0012's step 6. The instruction to show the two words at once, unasked, and only to the person it is talking with reaches it in the `challenged` line itself, as `next`, which the agent reads from its background task. Once paired, pm reads the same passage in its role from the factory space, in full, since the budget never lowers the role.
- Instead of: a line in the frame's usage text (RFC 0001, "In `nxs prime`"), which every session would print and which no unpaired session can read; a prime part for an unpaired session, which has no space to read.
- Topics: pairing, prime
