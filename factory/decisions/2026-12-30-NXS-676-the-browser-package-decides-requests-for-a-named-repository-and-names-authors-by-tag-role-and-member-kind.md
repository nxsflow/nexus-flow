# 2026-12-30 · NXS-676 · The browser package decides requests for a named repository and names authors by tag, role and member kind

- Decided by: pm, with manufakt.io's pm, on the coder's proposal
- Why: manufakt.io's factory page shows a project's requests and lets the owner decide them (their G4). A browser has no checkout, so it can't read the repository it acts for from `nexus-flow.toml`, and the page must not need RFC 0009's table to know which buttons to draw. So:
  - Every request call names the coordination space and the repository it acts for, by its record's name as `repositories(spaceId)` lists it. A name no record holds is `invalid`.
  - Four verbs, `requestAccept`, `requestDecline`, `requestDone` and `requestReopen`, plus `requestComment`, not one `requestTransition`, as the board has one call per verb. Decline and reopen need a reason, which the types and the README say.
  - Each request carries `transitions`: what the named repository may take on it now, from RFC 0009's table and its side. RFC 0009's JSON has no such field; the package computes it from the seam's rule, so the two never disagree.
  - A request's `openedBy` and a thread entry's `author` are a `Person`, never a member id. Every `Person` the package gives, the board's and the tickets' included, gains `memberKind` (`device`, `agent`, `subAgent` or `null`), additively, so a page writes "pm (yr)" or "owner" with no personal display name.
  - `onChange` names `requests`, not the request: the page reads again, as for every other kind.
  - A request's `tickets` are those of the repository the call acts for, `null` when the database doesn't hold its space. Before, the seam read the first repository space the database held, which in a browser's database of several spaces could be another repository's.
- Instead of: one `requestTransition(…, transition, text?)` call; a member id as the author, which the package never shows; the changed request keys as a third argument of `onChange`'s listener, which would change its contract.
- Topics: browser, requests
