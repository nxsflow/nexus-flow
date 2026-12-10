# 2026-12-09 · NXS-383 · On manufakt.io's relay the first device creates the account and later devices pair in

- Decided by: Carsten (2026-12-09, NXS-383: "Ich würde sagen ja", after looking at how nexflowit-app solved it)
- Why: manufakt.io's backend keeps the first NoCentralDB identity per manufakt.io account and refuses a second (its MAN-29, following nexflowit-app), so a browser and `nxs` join one account the same way. Signed in to manufakt.io, `nxs` asks the backend for the account's identity: unknown, it creates the account and records the identity through an admission the backend signs (NoCentralDB RFC 0015); known, it pairs in and does not sync an account of its own into that relay. No link statement is written. Written into RFC 0001, "Sync", by NXS-399; the sign-in itself stays with NXS-388.
- Instead of: linking the local account with a separate manufakt.io account (NoCentralDB RFC 0010, "Linking accounts drawn per database"), which RFC 0001 described until then.
- Topics: sync, relay, accounts, pairing, manufakt-io
