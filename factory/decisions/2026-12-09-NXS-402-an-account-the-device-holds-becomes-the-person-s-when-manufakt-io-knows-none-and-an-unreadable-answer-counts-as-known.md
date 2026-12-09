# 2026-12-09 · NXS-402 · An account the device holds becomes the person's when manufakt.io knows none, and an unreadable answer counts as known

- Decided by: pm (NXS-402, points 2 and 3), as nexflowit-app does it
- Why: when manufakt.io's backend knows no identity for the person, the account `nxs` already holds is the first device's account and becomes the person's; its first admission records the identity. When the backend's answer cannot be read, `nxs` creates no account, so a backend that was down never leads to a second account. Written into RFC 0001 by NXS-405.
- Instead of: creating a fresh account beside the one the device holds; treating an unreadable answer as unknown.
- Topics: sync, relay, accounts, pairing, manufakt-io
