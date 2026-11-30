# 2026-11-30 · NXS-257 · A fingerprint is compared without its whitespace

- Decided by: coder on NXS-257; provisional until the owner approves the PR
- Why: a person reads the twelve blocks of five digits from another screen or a message, where the spaces between the blocks may be lost or doubled; the digits are what the comparison is about. Any other difference, a wrong or missing digit included, is a mismatch.
- Instead of: comparing the text exactly as NoCentralDB prints it, which refuses a correct fingerprint for its spacing; parsing the flag into blocks, which NoCentralDB 0.1.0-beta.1 offers no parser for.
- Topics: members, nxs
