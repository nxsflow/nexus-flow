---
type: feature
tickets: [NXS-651]
facade: breaking
---
`nxs needs-owner` puts what waits on the owner on the board of the coordination space: pm posts a PR, a ticket or anything with a URL, the owner replies, marks it done, reopens, closes or reprioritizes it, and pm learns of the answer with `nxs needs-owner watch`. A repository's ticket link and a goal's target date can now be set from the command line.

## Problem
A question or a PR that waited on the owner went through the coordinator by hand, and nothing kept it until the owner answered: pm could not see what still waited, and the owner had no single queue to work through.

## Use
- `nxs needs-owner post --pr <n> | --ticket <key> | --url <url> --summary <text> --priority P0..P4 [--goal <goal> | --no-goal] [--chat <url>] [--ticket-priority P0..P4]` posts an entry; a ticket `nxs` cannot resolve needs `--goal` or `--no-goal` (`goal_required`).
- `nxs needs-owner list [--mine] [--held] [--all]` prints the board in its order; `show <entry>` one entry with its thread.
- `nxs needs-owner reply <entry> --body <text>` answers and gives the turn to the other side; `done <entry> [--comment <text>]`, `reopen <entry> --reason <text>`, `close <entry> --reason <text>` and `priority <entry> P0..P4 [--reason <text>]` change it. pm may post, reply, and mark done or close its own entries; anything else is refused with `board_change_needs_a_person` or `board_not_your_entry`, and a change the state does not allow with `board_transition_not_allowed`, which carries the entry's `state`.
- `nxs needs-owner watch [--once] [--mine]` prints one JSON line per open entry, then one per post, reply and change, in the line format of `nxs request watch`. The watch syncs while it runs; in a session signed in to manufakt.io, it and `nxs request watch` now sync through the stage's relay with a relay token, as `nxs sync` does, where before they never reached that relay. Run no `nxs sync --watch` beside a watch: a change another process syncs in first does not reach it.
- `nxs repository set --ticket-link 'https://linear.app/<team>/issue/{ticket}'` sets the link an entry's ticket gets; an empty value clears it, and anything but an `https://` URL with `{ticket}` is refused with `ticket_link_invalid`. Every repository printed by `nxs` now carries `ticket_link`.
- `nxs space join-coordination --default [--name <name>]` joins the repository to the account's default coordination, the one for repositories in no group, and creates it when the device holds none. Only a person's device may; pm and role sessions are refused with `default_needs_a_person`. Sync first, so a default another device created is found.
- `nxs goal add` and `nxs goal edit` take `--target-date YYYY-MM-DD` (an empty value clears it on edit), and a goal's JSON carries `target_date`; a day that does not exist is refused with `target_date_invalid`.

On the seam, `Engine` gains `board`, `board_entry`, `board_for_ticket`, `board_post`, `board_reply`, `board_done`, `board_reopen`, `board_close`, `board_priority`, `board_watch`, `repository_set_ticket_link` and `coordination_join_default`, `CoordinationError` the variant `DefaultNeedsAPerson`, and `Error` the variant `Error::Board`, so a `match` on `Error` must now name it or end with `_`.
