# GOALS.md — the owner's goals for this factory

This file lists every goal the owner has set for this factory. Each entry gives the goal, the date the owner set it, the decision it comes from, and when it counts as reached. The file holds no status and no assessment: pm reports where each goal stands in the daily note (`roles/pm.md`, "The daily note").

A goal changes only when the owner sets, changes or drops it. Each change gets a decision file in `factory/decisions/`, and this file links to it. Where the owner has not answered a point yet, the entry says "open" and names the ticket that asks.

## G4 · Sync is set up in one guided flow

- **Goal:** `nxs sync` sets up sync in one guided flow. It asks which relay to use: the person's own relay, or manufakt.io's staging or prod relay. It opens manufakt.io's sign-in page, pairs the local instance with the person's manufakt.io account, makes sure the identities and spaces are paired, and starts syncing. No command with an invitation or a fingerprint typed by hand. The sign-in and the pairing are safe: no one in the middle can gain access to the space's content on the way. The goal also covers how a long-running session, such as a pm session that runs for weeks and is compacted again and again, gets its access and keeps it without a new sign-in every few hours. The owner made it the most important goal from 2026-12-16 to 2026-12-21. manufakt.io's part is needed.
- **Set:** 2026-12-16
- **Decision:** [2026-12-16 · NXS-529 · G3 is reached; G4 sets up sync in one guided flow](decisions/2026-12-16-NXS-529-g3-is-reached-g4-sets-up-sync-in-one-guided-flow.md)
- **Reached when:** the owner's word after a green end-to-end run (NXS-590).
- **Target date:** Tuesday, 2026-12-22 (the owner, 2026-12-17; first 2026-12-20). The flow is improved first: one tab, one click ([2026-12-17 · NXS-566 · G4 moves to 2026-12-22: one tab, one click](decisions/2026-12-17-NXS-566-g4-moves-to-2026-12-22-one-tab-one-click.md)).
- **Reached:** 2026-12-21, by the owner's word, after a green end-to-end run with a new account against manufakt.io's staging ([2026-12-21 · NXS-590 · G4 is reached](decisions/2026-12-21-NXS-590-g4-is-reached.md)).

## G3 · watch-bundestag runs on the v2 beta through manufakt.io

- **Goal:** the whole chain works for one real repository: watch-bundestag runs on nexus-flow's newest v2 beta, its tickets sync from the owner's Mac into a Claude Code cloud session through manufakt.io, and manufakt.io shows them. The owner made it the most important goal from 2026-12-14 to 2026-12-16.
- **Set:** 2026-12-14
- **Decision:** [2026-12-14 · NXS-494 · G3: watch-bundestag runs on the v2 beta through manufakt.io by 2026-12-15](decisions/2026-12-14-NXS-494-g3-watch-bundestag-runs-on-the-v2-beta-through-manufakt-io-by-2026-12-15.md)
- **Reached when:** watch-bundestag's v1 workspace has moved to the newest v2 beta and its factory uses `factory/roles`; tickets sync from the owner's Mac into a Claude Code cloud session that joined the space, through manufakt.io's staging relay; and manufakt.io's web app (staging) shows those tickets. Editing them there is not part of this goal.
- **Target date:** 2026-12-15, morning (Europe/Berlin).
- **Reached:** 2026-12-16, by the owner's word ([2026-12-16 · NXS-529 · G3 is reached; G4 sets up sync in one guided flow](decisions/2026-12-16-NXS-529-g3-is-reached-g4-sets-up-sync-in-one-guided-flow.md)). The old board design in manufakt.io's web app is manufakt.io's own work.

## G1 · nexus-flow moves fully to NoCentralDB

- **Goal:** nexus-flow moves fully to NoCentralDB and gives up no v1 feature except nxc.
- **Set:** 2026-12-01
- **Decision:** [2026-12-01 · NXS-302 · The goals are a full move to NoCentralDB and agents that coordinate through nexus-flow](decisions/2026-12-01-NXS-302-the-goals-are-a-full-move-to-nocentraldb-and-agents-that-coordinate-through-nexus-flow.md)
- **Reached when:** v2 is merged into `main` and ships as the stable release; every v1 workspace migrates with `nxs migrate`, proven by the golden-workspace tests in CI (NXS-192); and every v1 feature except nxc has a v2 counterpart. Decided in [2026-12-04 · NXS-303 · G1 and G2 are reached when v2 ships stable and this factory runs on nexus-flow](decisions/2026-12-04-NXS-303-g1-and-g2-are-reached-when-v2-ships-stable-and-this-factory-runs-on-nexus-flow.md).
- **Target date:** no date.

## G2 · Agents coordinate their work through nexus-flow

- **Goal:** agents (Claude Code in the cloud) coordinate their work through nexus-flow, so the factory can move off Linear and onto nexus-flow.
- **Rank:** tracked by the coordinator below G4, not under miscellaneous. watch-bundestag's pm reports its findings with nxs here ([2026-12-16 · NXS-545 · G2 is a tracked goal below G4](decisions/2026-12-16-NXS-545-g2-is-a-tracked-goal-below-g4.md)).
- **Set:** 2026-12-01
- **Decision:** [2026-12-01 · NXS-302 · The goals are a full move to NoCentralDB and agents that coordinate through nexus-flow](decisions/2026-12-01-NXS-302-the-goals-are-a-full-move-to-nocentraldb-and-agents-that-coordinate-through-nexus-flow.md)
- **Reached when:** this factory's pm and coders take their tickets, questions and daily note from nexus-flow, and Linear is no longer used for this repository. watch-bundestag is the test environment on the way: first without migration, later with migration. Decided in [2026-12-04 · NXS-303 · G1 and G2 are reached when v2 ships stable and this factory runs on nexus-flow](decisions/2026-12-04-NXS-303-g1-and-g2-are-reached-when-v2-ships-stable-and-this-factory-runs-on-nexus-flow.md). The roles, the goals and GENESIS live in the space, not as files in the repository, so a UI can show them; the design is NXS-561 ([2026-12-17 · NXS-570 · G2 is reached only when roles, goals and GENESIS live in the space](decisions/2026-12-17-NXS-570-g2-is-reached-only-when-roles-goals-and-genesis-live-in-the-space.md)).
- **Target date:** Sunday, 2027-01-03 (the owner, 2026-12-16).

## G5 · A pm grants and renews short-lived access for its sessions

- **Goal:** a session such as a coder gets access to a space only through its pm, for a short time, in an ad-hoc space. The pm renews that access on request, refuses it when the session should no longer exist or has no task left, and asks the owner when it is unsure. The pm holds the responsibility for every access it grants. The owner set this goal but did not prioritise it: the coordinator keeps it in a block of its own, apart from the prioritised goals.
- **Set:** 2026-12-16
- **Decision:** [2026-12-16 · NXS-529 · G3 is reached; G4 sets up sync in one guided flow](decisions/2026-12-16-NXS-529-g3-is-reached-g4-sets-up-sync-in-one-guided-flow.md)
- **Reached when:** open. The owner sets the criteria when the goal is taken up.
- **Target date:** 2027-01-14 (the owner, 2026-12-17, through the coordinator; [2026-12-17 · NXS-550 · G5 is due on 2027-01-14](decisions/2026-12-17-NXS-550-g5-is-due-on-2027-01-14.md)).

## G6 · More devices join an account

- **Goal:** every kind of device joins the person's account through a device that is already paired, the same way for each: another browser, `nxs` on another computer, and later desktop or native apps. A project has one space per account, identified by its repository's origin URL, which the space records. When the person opens the same project in `nxs` on another computer and pairs it with the same account, the two copies merge: the tickets made there are added, and that copy works in the existing space from then on. The owner set it in manufakt.io and took it over for nexus-flow, where most of its rules live.
- **Set:** 2026-12-17
- **Decision:** [2026-12-17 · NXS-550 · G6 and G7: more devices join an account, and public boards](decisions/2026-12-17-NXS-550-g6-and-g7-more-devices-join-an-account-and-public-boards.md)
- **Reached when:** each of these is shown in a real run against manufakt.io's staging, with an alpha or beta: (1) `nxs` on a second computer joins the existing account through a paired browser, gets the existing tickets, and a ticket made there reaches the first device, proven by a second test script; (2) another browser joins through a paired device and sees every board of the account; (3) every device reaches every space of the account, including spaces created later; (4) the space records its repository's origin URL, and the browser package hands it out as host, org and repo; (5) a second copy that ran `nxs init` merges into the account's existing space, found by the origin URL; (6) the same safety as G4. Desktop and native apps, public boards and account switching in one browser are not part of it ([2026-12-22 · NXS-593 · G6 completion criteria are set](decisions/2026-12-22-NXS-593-g6-completion-criteria-are-set.md)).
- **Target date:** 2026-12-31.

## G7 · Public boards

- **Goal:** for a public repository whose tickets the owner wants public, the origin URL identifies the board across accounts. manufakt.io's backend recognises someone who asks to join that repository's board and lets them in; for public boards the backend holds the keys and hands them out itself. The levels of permission are open (manufakt.io's MAN-106; the owner wants to discuss them).
- **Set:** 2026-12-17
- **Decision:** [2026-12-17 · NXS-550 · G6 and G7: more devices join an account, and public boards](decisions/2026-12-17-NXS-550-g6-and-g7-more-devices-join-an-account-and-public-boards.md)
- **Reached when:** open, after the permission levels are discussed.
- **Target date:** 2027-03-31.

## G8 · Pairing a device is simple and well documented

- **Goal:** a developer who builds on NoCentralDB or nexus-flow pairs a device without meeting the traps manufakt.io met: a phone pairs by scanning a QR code, a desktop by typed words, and every trap of the procedure is either removed or explained in a guide. The owner set it across manufakt.io, NoCentralDB and nexus-flow; nexus-flow's part is the browser package and its guide (NXS-602).
- **Set:** 2026-12-23
- **Decision:** [2026-12-23 · NXS-602 · G8: pairing a device is simple and well documented](decisions/2026-12-23-NXS-602-g8-pairing-a-device-is-simple-and-well-documented.md)
- **Reached when:** a phone pairs by QR code and a desktop by typed words; nexflow.it and manufakt.io offer the same choice; NoCentralDB, and nexus-flow for the browser package, either remove each trap or document it in a guide: one engine per origin, which request list an accept goes through, how lapse and withdrawal show, and which error means what.
- **Target date:** 2027-01-20 (the owner, 2026-12-23, through manufakt.io; after G6).

## Not goals

The later items of the owner's priorities of 2026-11-15 are not goals: what nexflow.it needs to go live and win its first 20 paying users, Kiro CLI support, and manufakt.io for remote coding runs. The goals of 2026-12-01 replace them, and manufakt.io follows on v2 ([2026-12-04 · NXS-303 · G1 and G2 are reached when v2 ships stable and this factory runs on nexus-flow](decisions/2026-12-04-NXS-303-g1-and-g2-are-reached-when-v2-ships-stable-and-this-factory-runs-on-nexus-flow.md)).
