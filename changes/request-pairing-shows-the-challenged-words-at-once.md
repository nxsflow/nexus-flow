---
type: fix
tickets: [NXS-649]
introduced: 0.703.0-alpha.13
facade: none
---
A session that joins your account through manufakt.io's page now shows you the two words the page asks for as soon as the page draws them, without your asking.

## Symptom
At the step where manufakt.io's page asks for two words, the session did not show them on its own: you had to ask it for the words at the positions the page named.

## When
A Claude Code session, or any agent session, ran `nxs session request-pairing` and you let it in on manufakt.io's page.

## Cause
The `challenged` line of `nxs session request-pairing` carried the positions and the words, but nothing that told the agent to show them, and nothing in what `nxs prime` or the shipped pm role gave the agent said so either.

## Fix
The `challenged` line now carries `next`, a sentence that names both positions with their words and says to show them to the person at once, unasked, and only in that conversation; run in a terminal, the command prints that sentence alone. The usage text of `nxs prime` and the shipped `factory/roles/pm.md` tell pm to show the line at once, unasked, and only to the person it is talking with.
