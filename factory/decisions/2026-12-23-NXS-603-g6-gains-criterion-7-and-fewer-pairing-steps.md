# 2026-12-23 · NXS-603 · G6 gains criterion 7, and pairing takes fewer steps

- Decided by: Carsten (2026-12-23, in pm's session, against pm's flowchart of every pairing path): "Kriterium 7 in G6."; "Der Browser, über den die Kopplung stattfindet, wird zum Gerät, auch dann, wenn das Konto frisch erzeugt wurde."; "Die Auswahl des Stages muss bleiben, weil der Nutzer genauso gut ein eigenes Relay hosten kann."; "Rückfrage entfällt".
- Criterion 7: a Claude Code cloud session without a browser initialises a project that is on none of the person's computers and couples it with the relay. The session stays an agent member. The browser through which the person accepts the pairing is the device, also for an account created in that browser: it creates the repository space, writes its origin and adds the session as agent. Due with G6, 2026-12-31.
- Fewer steps on every path:
  1. `nxs init` folds into `nxs sync`: once paired, nxs is a device, finds the project's space by its origin URL and joins it, or creates it and writes `nexus-flow.toml`.
  2. The choice of target stays (a manufakt.io stage or the person's own relay), preselected from `nexus-flow.toml`.
  3. The question before a merge goes; the merge reports what it copied afterwards. This replaces the decision of 2026-12-22 to ask once ([2026-12-22 · NXS-554](../../docs/rfc/0012-sync-set-up-in-one-flow.md), "Decisions").
  4. The "Koppeln" click on the loopback path goes; the two words stay on the path without a browser.
  5. A signed-in browser that is not yet a device posts its pairing request by itself.
  6. An agent session pairs on one page: the link carries the device code, the page shows code, repository and role, and two typed words pair. `nxs member requests`, the three words of `nxs account confirm-session` and `nxs member add --role pm` are no longer needed for it.
- What stays: sign-in, the terms once per account, the two words wherever no local channel carries the invitation, Safari's second tab.
- Why: the owner found the paths had too many steps, and several answers already follow from the person's first command or link. The two words, the sign-in and the terms are what keep someone in the middle out; they stay.
- Instead of: a second stage of G6 after 2026-12-31 (offered by pm; the owner took the criterion into G6).
- Topics: goals, sync, pairing, devices, agents, manufaktio
