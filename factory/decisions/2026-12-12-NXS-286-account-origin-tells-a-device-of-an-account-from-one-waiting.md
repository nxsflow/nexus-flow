# 2026-12-12 · NXS-286 · `Account::origin()` tells a device of an account from one waiting to be paired

- Decided by: coder on NXS-286
- Why: the pinned SDK has `Account::origin()`, `None` while a database waits to be paired, which the owner named as the probe's replacement on NXS-275; it asks the SDK directly and opens no throwaway database.
- Instead of: keeping the probe, which pairs a throwaway agent to learn whether the database holds the account key.
- Topics: nocentraldb, stop-gap, members
- Supersedes: 2026-11-30-NXS-275-a-probe-tells-a-device-of-an-account-from-one-waiting-until-the-pin-moves.md
