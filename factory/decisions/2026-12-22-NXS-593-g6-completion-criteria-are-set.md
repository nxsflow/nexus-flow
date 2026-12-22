# 2026-12-22 · NXS-593 · G6 completion criteria are set

- Decided by: Carsten (2026-12-22, in pm's session: "Ja, Kriterien so übernehmen", to pm's proposal of the same day).
- Why: G6 had no criteria, so no coder could start on it, and it is the most important goal for nexus-flow since G4 was reached on 2026-12-21. G6 is reached when each of these is shown in a real run against manufakt.io's staging, with an alpha or beta:
  1. `nxs` on a second computer: a fresh clone of a project that already syncs joins the existing account through a browser that is already paired. `nxs sync` brings in the existing tickets, a new ticket made there reaches the first device, and no code, invitation or fingerprint is typed by hand. A second manual test script, separate from the one for G4, proves it.
  2. Another browser: a browser that is not yet a device of the account joins through a device that is already paired (the CLI or another browser) and sees every board of the account.
  3. Every device reaches every space of the account, including spaces created after it paired. NoCentralDB already ships the rule; nexus-flow verifies it end to end and closes any gap on its side.
  4. The space records its repository's origin URL: `nxs init` writes it, existing spaces receive it, and the browser package hands it out as host, org and repo, so manufakt.io can name a board `<org>/<repo>`.
  5. Two copies merge: when `nxs init` already ran on the second computer and tickets were made there, pairing that computer with the same account finds the existing space by its origin URL, adds those tickets to it, and that copy works in the existing space from then on. The second mode of the test script proves it.
  6. The same safety as G4: confirmation through randomly drawn words, nothing typed by hand, no one in the middle can gain access to a space's content.
- Not part of G6: desktop and native apps (the goal's "later"), public boards (G7), and switching accounts in the same browser (manufakt.io's own work).
- If the merge (criterion 5) is not ready by 2026-12-31, pm recommends counting criteria 1 to 4 as the milestone and moving the merge to a second stage of G6, rather than taking a shortcut. That is the owner's call when it comes up.
- Instead of: leaving the criteria open until the first tickets were built.
- Topics: goals, sync, pairing, devices, manufaktio
