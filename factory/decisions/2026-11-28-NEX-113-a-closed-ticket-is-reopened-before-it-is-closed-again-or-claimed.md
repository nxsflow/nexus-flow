# 2026-11-28 · NEX-113 · A closed ticket is reopened before it is closed again or claimed

- Decided by: coder on NEX-113
- Why: RFC 0002 does not say what `close` does to a closed ticket, nor `claim`. A second close would overwrite the resolution and the closing comment, which are fields, not notes, so the first reason would be lost silently (GENESIS.md, "Nothing is lost silently"); a claim would put a closed ticket `in_progress` without the reopen that clears its resolution and records why. So `close` of a closed ticket and `claim` of one are `validation`, each naming `nxs ticket reopen`, and `reopen` of a ticket that is not closed is `validation` too. An `in_progress` ticket may be claimed again, by another holder, which is how a lane hands a ticket on. None of them writes anything when refused.
- Instead of: letting a close overwrite the last close, which loses its reason; or letting `claim` reopen a closed ticket implicitly, which would leave a closed ticket's resolution standing beside `in_progress` or reopen it without a reason.
- Topics: tickets, nxs, v2
