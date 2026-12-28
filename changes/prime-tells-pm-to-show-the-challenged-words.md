---
type: fix
tickets: [NXS-649]
introduced: 0.703.0-alpha.13
facade: none
---
`nxs prime` now tells a pm session to show the two words of a pairing challenge to the person at once, without being asked.

## Symptom
A pm session that joined your account through manufakt.io's page waited for you to ask before it showed the two words the page asked for.

## When
A session ran `nxs session request-pairing` and you let it in on manufakt.io's page.

## Cause
Nothing in what `nxs prime` prints told the session what to do when the request is challenged.

## Fix
The usage text `nxs prime` prints first gains one line: when `nxs session request-pairing` prints `challenged`, the session shows its two words at their positions at once, unasked, and only to the person it is talking with, never in a ticket, a decision, a note or a log.
