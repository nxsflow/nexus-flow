# 2026-12-13 · NXS-451 · The recovery code passes only through the terminal

- Decided by: owner
- Why: `nxs` serves agents first, and an agent's output lands in transcripts, logs and tickets, which never hold a secret (GENESIS.md). So `--json`, `--md` and command-line arguments never carry the recovery code; `nxs` reads it only from a prompt or stdin, and a run that would show it without a terminal fails with `terminal_required`. An app keeps the code through the seam's `RecoveryCode`, which no serializer can write. Allowing more later is additive; withdrawing it once scripts read it is not. Option (a) of question 2. RFC 0001, "Recovering an account and removing a lost device".
- Instead of: (b) also printing the words in `nxs account recovery-code --json`, for an app or a script that keeps the code itself.
- Topics: pairing, recovery, rfc
