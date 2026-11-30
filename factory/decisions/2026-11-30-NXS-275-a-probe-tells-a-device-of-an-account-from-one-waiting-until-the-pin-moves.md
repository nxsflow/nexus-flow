# 2026-11-30 · NXS-275 · A probe tells a device of an account from one waiting to be paired, until the pin moves to 0.2.0-beta.1

- Decided by: Carsten (on NXS-275, 2026-11-30)
- Why: NoCentralDB 0.1.0-beta.1 has no public accessor; the probe uses only documented public behaviour and changes nothing; `Account::origin()` in 0.2.0-beta.1 replaces it (NXS-277).
- Instead of: refusing `nxs device join` on an existing device database until the accessor ships; reading the SDK's private version byte.
- Topics: nocentraldb, stop-gap, members
