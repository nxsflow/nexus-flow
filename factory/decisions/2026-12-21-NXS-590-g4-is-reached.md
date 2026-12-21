# 2026-12-21 · NXS-590 · G4 is reached

- Decided by: Carsten (2026-12-21, in pm's session: "Ich werde es bei Gelegenheit testen; für mich gilt das Ziel G4 damit als erreicht.").
- Why: the owner ran the end-to-end script `tests/manual/sync-new-account.sh` with v0.702.0-alpha.18 against manufakt.io's staging, and it passed from start to finish. In a fresh repository with its own data directory, a single `nxs sync` offered the relay, opened manufakt.io's sign-in, created a new account, made the browser a device of that account, wrote the account into `nexus-flow.toml` and reached "in sync". manufakt.io's web app showed the board with the test ticket. No invitation and no fingerprint was typed by hand. For that run the fresh test address first went through staging's waitlist. Since then staging's sign-up admits the test domain directly (staging only, never prod). The run without the waitlist step is still to come, and the owner will do it when convenient. Account switching in the same browser is manufakt.io's own follow-up.
- Instead of: keeping G4 open until the run without the waitlist step.
- Topics: goals, sync, pairing, manufaktio
