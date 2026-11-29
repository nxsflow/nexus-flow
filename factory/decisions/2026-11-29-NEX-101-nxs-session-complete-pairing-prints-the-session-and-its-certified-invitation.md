# 2026-11-29 · NEX-101 · nxs session complete-pairing prints the session and its certified invitation, as session start does

- Decided by: coder on NEX-101
- Why: RFC 0001's "Public surfaces" names `nxs session complete-pairing <response>` but no JSON for it, and step 4 of "Starting pm" needs pm's invitation, now carrying the account's certificate, for `nxs member add <invitation> --role pm`; only the completed database can print it, since the pairing request carries no certificate. It prints `{session, member, invitation}`, the shape of `nxs session start`, with `member` `null` until R16 (NEX-259). It runs as the session `NXS_SESSION` names and refuses without it, as `nxs session end` does. pm was told; the shape waits for the owner's confirmation with the PR.
- Instead of: `{member_id, account_fingerprint, state}`, the shape of `nxs device join`, which carries no invitation for the device to add.
- Topics: sessions, cli, members, v2
