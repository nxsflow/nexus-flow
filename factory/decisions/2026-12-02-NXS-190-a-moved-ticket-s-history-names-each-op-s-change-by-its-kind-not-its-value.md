# 2026-12-02 · NXS-190 · A moved ticket's history names each op's change by its kind, not its value

- Decided by: coder on NXS-190
- Why: RFC 0008's history prints "what it changed" for each v1 op, and the migration record holds that as `kind` (domain, target kind, op type and field) and `outcome`; the op's value is only inside `payload`, v1's canonical op bytes. Decoding them in the store would restate v1's op encoding in a second place, so `nxs ticket history` prints the kind and the outcome, and a later ticket can add the value.
- Instead of: decoding `payload` in the store to print each op's value, which copies v1's encoding out of `nexus-flow-sync`.
- Topics: migration, tickets
