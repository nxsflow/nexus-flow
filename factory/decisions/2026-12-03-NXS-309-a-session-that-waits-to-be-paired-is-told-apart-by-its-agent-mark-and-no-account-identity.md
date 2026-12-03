# 2026-12-03 · NXS-309 · A session that waits to be paired is told apart by its agent mark and no account identity

- Decided by: coder on NXS-309
- Why: `nxs session invitation` must refuse pm before `complete-pairing` and print for a role session, whose invitation has no certificate either; NoCentralDB 0.2.0-beta.2 exposes no accessor for an invitation's form, but `Account::identity()` is `None` exactly while a database waits to be paired, and only pm's folder holds the `agent` mark (NEX-265).
- Instead of: reading the invitation text's version byte, which re-implements an SDK internal and breaks silently when the pin moves; refusing every session without a certificate, which would refuse every role session.
- Topics: sessions, pairing, v2
