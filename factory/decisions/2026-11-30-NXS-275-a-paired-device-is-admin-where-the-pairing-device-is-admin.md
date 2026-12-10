# 2026-11-30 · NXS-275 · A paired device is admin where the pairing device is admin, and `nxs device pair` writes its spaceMember record

- Decided by: Carsten (on NXS-275, 2026-11-30)
- Why: NoCentralDB's `account.pair` adds it so, it matches RFC 0001's roles table (the owner's devices: admin), and the member that adds another writes its record in the same step.
- Instead of: pairing as a writer and having an admin add the device as `developer`, which waits for `--fingerprint` (NEX-257).
- Topics: nocentraldb, members, roles
