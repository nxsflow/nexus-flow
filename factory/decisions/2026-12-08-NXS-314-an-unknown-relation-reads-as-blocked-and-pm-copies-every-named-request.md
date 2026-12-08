# An unknown relation reads as blocked, and pm copies every request a session's tickets name

- Date: 2026-12-08
- Ticket: NXS-314
- Decided by: the owner (option A, "Ich stimme der Empfehlung zu")

## Decision

A ticket stores only its request's id. Whether the ticket waits for the request or serves it depends on the request's `to`. A reader who can resolve neither the request nor a copy of it:

- reads `key`, `relation` and `status` as `null`;
- reads the ticket as blocked, even where the ticket serves the request.

pm copies into a role session's ad-hoc space every request that the session's tickets name, whether a ticket waits for it or serves it. A role session therefore sees its own serving ticket as serving (NXS-165).

## Not taken

- B: store `relation` and `key` on the ticket when linking. These values go stale when the request's `to` is edited.
- C: count an unknown relation as serving. A waiting ticket would then read as ready, which breaks "errs on the side of waiting".
