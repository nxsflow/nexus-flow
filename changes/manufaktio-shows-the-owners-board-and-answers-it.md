---
type: feature
tickets: [NXS-651]
facade: changed
---
The browser package reads the owner's board of a coordination space and writes the owner's answers, so manufakt.io shows the entries that wait on the owner and lets them be worked through on the page.

## Problem
manufakt.io could show a space's tickets, but not what waits on the owner: the board lived in the coordination space with no export to read or answer it, a page could not tell which coordination space is the account's default, and a goal's target date and a repository's ticket link did not reach the browser.

## Use
- `await engine.board(spaceId, filter?)` answers the entries of the coordination space `spaceId` as `BoardEntry[]` in the board's order; `filter` is `{ held?, repository?, all? }`, as the flags of `nxs needs-owner list`. `await engine.boardEntry(spaceId, key)` answers one entry with its `thread` and `check`, or `null`, and `await engine.boardForTicket(spaceId, repository, ticket)` the open entries that name one ticket, for a ticket card. `entryLink` opens an entry on the relay's own site, built from the relay URL the page gave `sync`.
- `boardDone(spaceId, key, comment?)`, `boardReply(spaceId, key, body)`, `boardPriority(spaceId, key, priority, reason?)`, `boardReopen(spaceId, key, reason)` and `boardClose(spaceId, key, reason)` run the checks of `nxs needs-owner` as a person's device and answer the `BoardEntry`; a refusal rejects with a kebab-case `kind`, such as `board-transition-not-allowed`, and RFC 0014's code verbatim as `code`, such as `board_transition_not_allowed`. On a space that is no coordination space, held or not, a write rejects with `entry-not-found` and `code: "entry_not_found"`, as on an entry the board does not hold. A malformed space id rejects with `invalid`, in every call that takes one.
- `await engine.repositories(spaceId)` answers the repository records of a coordination space, each `{ name, space, left, ticketLink }` as `nxs repository list` gives them, `space` the repository's space id, and the goals that `await engine.goals(spaceId)` and `engine.goal(spaceId, key)` answer now carry `targetDate`. A space that is no coordination space answers `[]` or `null`.
- `spaces()` marks the account's default coordination space with `isDefault: true`, and every other space with `false`. Its `kind` can be `"factory"` (RFC 0013): a factory space is no project and has no board, so a page that lists projects keeps only `"repository"`, and one that shows the board only `"coordination"`. `onChange` names a change of the board as `board`, a new `Change` kind, under the coordination space.
- In what `tickets(spaceId)` answers, each project now carries its epic's own fields, every key of a `TicketItem` (`state`, `rank`, `priority`, `assignee` and the rest) beside `tickets`, where it had only `id`, `key`, `title` and `tickets`. The epic's `rank` counts in the same order as the other items, and its `state` is its own. The TypeScript type `Project` now extends `TicketItem`. On the seam, `Project` holds the epic's item in `epic` instead of the fields `id`, `key` and `title`.

On the seam, `Engine::default_coordination` gives the account's default coordination space among those the database holds.
