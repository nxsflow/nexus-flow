# 2026-11-30 · NXS-257 · A fingerprint mismatch is forbidden, and its message does not show the fingerprint

- Decided by: coder on NXS-257; provisional until the owner approves the PR
- Why: RFC 0001 refuses a mismatch with `forbidden`, as NEX-99 refuses an unknown account; a new error `FingerprintMismatch` keeps the two cases apart for the engine's callers. Its message tells the person to compare again by a second channel and does not print the invitation's fingerprint, since one copied from the refusal would skip the comparison the flag stands for.
- Instead of: a new error kind such as `fingerprint_mismatch`, which RFC 0001 does not name and which would add to the output contract without the owner; printing the expected fingerprint to help the person.
- Topics: members, errors, nxs
