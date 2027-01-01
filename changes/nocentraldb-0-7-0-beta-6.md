---
type: fix
tickets: [NXS-688]
introduced: 0.703.0-beta.2
facade: none
---
nxs reads about three to seven times faster: `nxs ticket next` and `nxs ticket list` take about 0.4 s instead of 1.5 s on a space the size of this repository, because nexus-flow now builds on NoCentralDB 0.7.0-beta.6.

## Symptom
Commands that read many tickets or decisions were slow. On a space with 696 tickets, 1009 notes and this repository's decisions and rules, a release build took about 1.5 s for `nxs ticket next` and `nxs ticket list`, 1.1 s for `nxs ticket show`, and 0.6 s for `nxs decision list` and `nxs prime`.

## When
Since nexus-flow took NoCentralDB 0.7, on every read, and the more fields a command read, the more it cost.

## Cause
NoCentralDB 0.7 worked out the member's id again from its key for every field of every object it read, which costs two elliptic-curve multiplications each time (NOC-1099).

## Fix
NoCentralDB 0.7.0-beta.6 works the id out once. On the same space and machine, as the median of five runs after a warm-up, release builds before and after this change:

| Command | Before | After |
| --- | --- | --- |
| `nxs ticket next` | 1531 ms | 396 ms |
| `nxs ticket list` | 1534 ms | 399 ms |
| `nxs ticket show` | 1148 ms | 163 ms |
| `nxs decision list` | 635 ms | 205 ms |
| `nxs prime` | 603 ms | 205 ms |

What each command prints is unchanged, byte for byte, in text and with `--json`. The relay's protocol is unchanged, so a relay on 0.7.0-beta.5 serves this release as before.
