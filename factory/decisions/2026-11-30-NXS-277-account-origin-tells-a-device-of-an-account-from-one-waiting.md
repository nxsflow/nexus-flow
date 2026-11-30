# 2026-11-30 · NXS-277 · Account::origin() tells a device of an account from one waiting to be paired

- Decided by: Carsten (on NXS-275, 2026-11-30, for the pin move to 0.2)
- Why: NoCentralDB 0.2.0-beta.2 brings `Account::origin()`, `None` while a database waits to be paired, which answers directly what the probe asked by pairing a throwaway agent.
- Instead of: keeping the probe of NXS-275.
- Topics: nocentraldb, stop-gap, members
- Supersedes: 2026-11-30-NXS-275-a-probe-tells-a-device-of-an-account-from-one-waiting-until-the-pin-moves.md
