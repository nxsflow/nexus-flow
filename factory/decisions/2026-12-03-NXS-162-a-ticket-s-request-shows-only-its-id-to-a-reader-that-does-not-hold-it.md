# 2026-12-03 · NXS-162 · A ticket's request shows only its id to a reader that does not hold it

- Decided by: coder on NXS-162
- Why: RFC 0009 gives a ticket's `request` the keys `id`, `key`, `relation` and `status`, with `status` `null` for a reader who cannot resolve the reference, but the ticket stores only the reference: the key lives on the request, and the relation turns on the request's `to`. A reader that holds no copy of the request, such as a role session, can therefore tell only its id, so `key`, `relation` and `status` are all `null` for it, and `TicketRequest` carries the three as options. The copy in a role session's ad-hoc space (NXS-163) may fill them later; pm was told of the gap.
- Instead of: an empty key and a guessed relation, which would read as facts; or storing the key and relation on the ticket, a change to a stored format the RFC does not make.
- Topics: requests, tickets, json, v2
