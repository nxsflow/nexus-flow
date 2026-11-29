# 2026-11-29 · NEX-206 · A further device joins by NoCentralDB's pairing, in three commands

- Decided by: Carsten
- Why: RFC 0001 named `nxs device join` without flags or JSON. It now mirrors NoCentralDB's pairing (NoCentralDB RFC 0010): `nxs device join --request` prints the new device's invitation, `nxs device pair <invitation>` on a device already in the account prints the answer, and `nxs device join --answer <code>` completes it. Each prints `{member_id, account_fingerprint, state}`. It stays scriptable, so agents can drive it. RFC 0001, "Joining a further device", says so.
- Instead of: (b) one interactive command that shows a QR code and waits, which agents cannot drive.
- Topics: devices, members, cli, v2
