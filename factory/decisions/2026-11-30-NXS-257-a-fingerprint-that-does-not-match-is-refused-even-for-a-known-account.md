# 2026-11-30 · NXS-257 · A fingerprint that does not match is refused, even for an account this device knows

- Decided by: coder on NXS-257; provisional until the owner approves the PR
- Why: RFC 0001 says `nxs` adds the device only when the fingerprint matches the one it computes. A member of a known account needs none, but one passed that differs means the person compared against the wrong account, and adding anyway would hide that. It is checked before anything is written, so the refusal changes nothing.
- Instead of: ignoring the flag for an account this device already knows, as NoCentralDB does.
- Topics: members, nxs
