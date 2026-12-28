# RFC 0014: The owner's board

Status: Draft

This RFC designs how `nxs` does by rule what the coordinator session does today by judgement, following the owner's decision of 2026-12-23 that there is no coordinator any more (RFC 0013, "The coordinator's duties go to `nxs`"), and the owner's board of 2026-12-17 (NXS-569). It covers the board's entries and their replies in the coordination space, who may write what, the `nxs board` commands, how a pm learns of the owner's answer without polling, the browser package's reads and writes, and the rules that decide whether an entry is shown: the goals' order, one code PR at a time per repository, the expedite lane, the checks on head, CI and conflicts, and reminders timed to the owner's working windows. Once it is decided, coding tickets can build the board in three steps manufakt.io can use one after the other, and the factory can switch from the coordinator to the board.

## What it solves

The owner reads one place for everything that waits for them, and answers there. Today that place is the coordinator's queue: pms send it cards, it checks them, ranks them by goal, and shows them to the owner. The owner decided on 2026-12-17 that manufakt.io's coordination page replaces the coordinator's queue ("Ja, ersetzt ihn"), and on 2026-12-23 that no coordinator session remains, because `nxs` carries out its duties deterministically (NXS-561). manufakt.io's G3 (MAN-122) needs the board in the browser package.

What the owner, the pms and manufakt.io need:

- **One board, ordered by what matters now.** Entries in the order of the goals they serve, then by urgency, then oldest first (owner, 2026-12-17, NXS-569).
- **Two answers: done, and ask back.** "Erledigt" and "Rückfrage" write into the coordination space only; they never start a session (owner, 2026-12-17).
- **pm proposes, `nxs` shows.** pm writes an entry and never shows or hides one, so no agent reorders the owner's queue (RFC 0013, "The coordinator's duties go to `nxs`").
- **A card is checked before it is shown, and pulled when its head moves.** The coordinator's checks on head, CI and conflicts become rules, with one code PR at a time per repository and an expedite lane.
- **A pm learns of the owner's answer without polling** (GENESIS.md, "Decide first, then build"; principle 3).
- **manufakt.io gets first what it needs first:** goals and entries, then their changes, then the rest.

Out of scope, each covered elsewhere:

- the goals' storage and order (RFC 0005, RFC 0013 "Goals"); this RFC only reads them;
- the factory space and its proposals (RFC 0013); this RFC adds one part to it;
- the summary `nxs` prints after a write, and `nxs check --quiet` for idle sessions (NXS-571, which builds on this RFC's records);
- the merge gate's decision whether a PR needs the owner (RFC 0010); the board shows what the gate or the merge rule already reserved for the owner, and decides nothing about it;
- the daily note (RFC 0007); it keeps pointing at what waits for the owner, which is now the board;
- a relay that calls a pm, a follow-up of its own (see "Learning of an answer without polling").

## The design

### Where the board lives

The board is the open entries of one coordination space. Every pm of the group writes there and every owner's device is admin there (RFC 0001, "Roles in a space"), so one board holds what every repository of the group brings to the owner, which the coordinator served for all factories. manufakt.io reads it as a device of the person's account.

A repository in no group has no board until it creates a coordination space of one with `nxs space create-coordination`. `nxs board post` refuses there with `no_coordination_space` and names that command. *Not taken:* entries in the repository space as well. The repository space has every coder as a writer, and a board per repository would split the owner's one queue (decided by the owner, 2026-12-28, NXS-610).

### The entry

An entry is one object in the collection `boardEntry` of the coordination space. Its fields follow the owner's entry format of 2026-12-17: a pm names what the entry is about and says it in one line, and the reader derives the rest.

| Field | Type | Holds |
| --- | --- | --- |
| `key` | `nc.string()` | Its readable id, `<tag>.<number>`, in the coordination space's one numbering per tag that goals and requests share (RFC 0005, "Goal ids") |
| `kind` | `nc.oneOf(["pr", "ticket", "other"])` | A pull request to merge, a ticket to answer, or anything else |
| `repository` | `nc.link("requestsRepository")` | The repository that posts it (RFC 0009, "Repositories in the space"): the project the entry belongs to |
| `pr` | `nc.int()` | For `pr`: the pull request's number, in the posting repository; for a stack, its top |
| `head` | `nc.string()` | For `pr`: the head commit pm hands the owner |
| `stack` | `nc.string()` | For `pr` in a stack: the numbers of the stack's other pull requests, bottom first, separated by spaces; unset otherwise |
| `ticket` | `nc.string()` | The ticket's key as the posting repository names it, such as `NXS-610` or `ka.7`; required for `ticket`, and for a `pr` that has one |
| `ticketRef` | `nc.ref("ticketsTicket")` | The ticket, when it is an `nxs ticket` in the posting repository's space |
| `ticketPriority` | `nc.int()` | The ticket's priority, 0 to 4, when `ticketRef` is unset: copied from the tracker by pm |
| `url` | `nc.string()` | For `other`: a link, shown as plain text and never fetched by `nxs` or the browser package |
| `summary` | `nc.string()` | What the owner is asked, in one line |
| `goal` | `nc.ref("goalsGoal")` | The goal it serves, in the coordination space or the posting repository's space; unset when it serves none |
| `priority` | `nc.int()` | The entry's own priority, 0 to 4 (`P0` to `P4`) |
| `state` | `nc.oneOf(["open", "done", "closed"])` | Open; done by a person; or closed by its pm |
| `stateAt`, `stateBy` | `nc.string()` | When and by which member `state` last changed |
| `priorityBy` | `nc.string()` | The member that last set `priority` |
| `chat` | `nc.string()` | Optional: a link to the posting pm's chat, for "go to chat"; readable by every member of the coordination space, and shown by manufakt.io on a person's device only (decided by the owner, 2026-12-28, NXS-610) |
| `createdAt`, `createdBy` | `nc.string()` | RFC 0001's author stop-gap, until R6 |

**The reader derives the link and the goal.** pm gives no URL for a pull request or a ticket. The reader builds the link from the repository's origin, which the repository space records (RFC 0012, "The repository's origin in the space"), and the number or key. A ticket in a tracker outside nexus-flow, such as Linear today, is linked through its repository's ticket link (see "The ticket link"), so the page links a ticket from its key alone, as the owner asked on 2026-12-17. Without one, it is shown as its key. *Not taken:* a URL on every entry, which pm would have to get right each time and which could point anywhere.

### The ticket link

A repository whose tickets live outside nexus-flow names how its ticket keys become links. RFC 0009's repository record, `requestsRepository`, gains one field:

| Field | Type | Holds |
| --- | --- | --- |
| `ticketLink` | `nc.string()` | A link template with the placeholder `{ticket}`, such as `https://linear.app/<workspace>/issue/{ticket}`; unset for a repository whose tickets are `nxs ticket`s |

A reader sets an entry's `link` from it when the entry names a ticket and `ticketRef` does not resolve: it replaces `{ticket}` with the ticket's key, percent-encoded. `nxs repository set --ticket-link <template>`, run in a checkout of the repository, writes it, and `--ticket-link ""` clears it. `nxs` refuses a template that does not start with `https://` or holds no `{ticket}`, with `ticket_link_invalid`. Any writer of the coordination space may set it through `nxs`, pm included, since a pm knows its tracker. Like `url`, the link is shown and never fetched.

It is a field of the record, not a value in `board-rules`, because it describes the repository, as its name and space do, and decides nothing an agent or the board's order follows: RFC 0013 puts in a factory space the rules no agent may change, and keeps records where they are written. It is also readable from the board's first step, before RFC 0013 builds the factory spaces, which is when factories still use Linear. *Not taken:* a `[tickets] link` key in the repository's `board-rules`, which only people could change, but which no reader has until the factory space exists.

**pm writes the goal and the ticket's priority while tickets live outside nexus-flow.** The owner asked the reader to take the goal and the ticket's priority from the ticket. A reader can do that only for an `nxs ticket` whose space it holds. So `nxs board post` fills `goal` from the ticket's `serves` reference to its goal in focus (RFC 0005, "Ranking") when `ticketRef` resolves, and takes `--goal` or `--no-goal` otherwise. Every entry therefore names its goal or says it serves none, as pm's cards do today (NXS-495). For the order, a reader takes the ticket's priority through `ticketRef` when it resolves, and else `ticketPriority`.

**Indexes.** `byKey` on `key`, `equal: 1`; `byState` on `state` and `createdAt`, `equal: 1`, which gives the open entries oldest first; `byTicket` on `repository`, `ticket` and `state`, `equal: 3`, which gives the open entries that name one ticket, for the board's ticket cards (owner, 2026-12-17); and `byRepository` on `repository`, `state` and `createdAt`, `equal: 2`, a pm's own entries.

An entry is never deleted. A mistaken one is closed.

*Not taken:* an entry as an RFC 0009 request addressed to the owner. RFC 0009 addresses requests to repositories only, and its statuses (accepted, declined) say what a receiving pm does with work. The owner neither accepts nor declines an entry: they merge, answer the ticket, or ask back. A record of its own keeps both models plain.

### The entry's link

Every entry has a stable link that opens it in a browser, so a needs-owner ticket can carry it and the owner marks the entry done from there (owner, 2026-12-28, NXS-610). `entryLink` is derived, never stored: the browser interface of the relay the reader syncs through, then `/coordination/<spaceId>?entry=<key>`, with the key percent-encoded. For manufakt.io's relay that is `https://app.<stage>.manufakt.io/coordination/<spaceId>?entry=<key>`, the stage `nxs sync` chose (RFC 0012). The key travels in the query, not as the last path segment, because a key holds a dot (`ka.12`), and a host may serve a last segment with a dot as a file (manufakt.io, 2026-12-28). It is `null` when the relay has no browser interface, such as a person's own relay, and the entry is then opened with `nxs board show`. The link names no member and holds nothing secret: it opens only for a device that holds the coordination space. pm puts it in the needs-owner ticket the entry stands for.

### The reply

Below each entry is a thread, each item an object in `boardReply`:

| Field | Type | Holds |
| --- | --- | --- |
| `entry` | `nc.link("boardEntry")` | The entry |
| `kind` | `nc.oneOf(["reply", "state"])` | A reply, or the record of a change of state or priority |
| `body` | `nc.string()` | The reply, or the reason for the change, Markdown |
| `side` | `nc.oneOf(["person", "pm"])` | Who wrote it: a person's device or a pm; written by `nxs` from the member's kind |
| `author`, `at` | `nc.string()` | The member and when, the stop-gap as above |

Its index `byEntry` on `entry` and `at`, `equal: 1`, reads a thread in order. A reply is never changed or deleted, so concurrent replies never conflict, as RFC 0009's thread.

**Whose turn it is** is derived, never stored. On an open entry, it is the owner's turn when the thread holds no reply, or the newest reply is from a pm. It is pm's turn when the newest reply is from a person: that is a "Rückfrage". A pm answers with a reply of its own, and the turn goes back to the owner. A stored "asked back" state would conflict when the owner asks back while pm replies, and would duplicate what the thread already says.

**A decision stays in the ticket.** A reply is not where the owner decides (GENESIS.md, "Decide first, then build"). When a reply settles a question on a ticket, pm writes it into the ticket, and marks the entry done once the ticket holds the answer.

### Who may write what

| Action | A person's device | A pm of the posting repository | Another pm | Role session |
| --- | --- | --- | --- | --- |
| Post an entry (`open`) | yes | yes | no | no |
| Reply | yes | yes | yes | no |
| Mark `done` a `pr` or `ticket` entry | yes | yes | refused: `board_not_your_entry` | no |
| Mark `done` an `other` entry | yes | refused: `board_change_needs_a_person` | refused | no |
| Reopen a `done` entry | yes | refused: `board_change_needs_a_person` | refused | no |
| Close (`closed`) | yes | yes | refused: `board_not_your_entry` | no |
| Set `priority` after posting | yes | refused: `board_change_needs_a_person` | refused | no |
| Update `head` and `stack`, record a check | yes | yes | refused: `board_not_your_entry` | no |

**Done means what was asked has happened.** For a `pr` entry that is the merge, for a `ticket` entry the answer in the ticket. Both are facts a pm can see, so the posting pm marks such an entry done, as the owner decided for tickets (2026-12-28, NXS-610): "Falls Du Tickets meinst, dann kann das ein Agent machen." An `other` entry asks the owner for something only the owner can confirm, so only a person marks it done. A goal is not an entry: only a person marks a goal reached, as RFC 0005 and RFC 0013 have it, and an entry that names a goal changes nothing about it. `closed` means the entry is withdrawn without what it asked having happened.

A pm sets `priority` once, when it posts. Afterwards only a person moves it, as only a person moves a goal (RFC 0005, "Status"), so no agent reorders the owner's board. A pm acts for the posting repository as RFC 0009 has a side act: it runs `nxs` in a checkout of that repository. A role session is not a member of the coordination space (RFC 0009, "Members and roles") and reaches none of this.

NoCentralDB grants rights per space, and every pm is a writer of the coordination space. So the rules marked "refused" are `nxs`'s and the seam's, as for goals and requests, and a writer that uses another client is not stopped (see "What it does not do"). Once R6 lands, a reader ignores a reopening, a priority, or a `done` on an `other` entry whose change a pm signed. The owner chose this guard over a space no agent writes (2026-12-28, NXS-610).

Each change of `state` or `priority` writes a `state` reply with the new value and the reason, so the entry's history stays readable until R6.

### Whether an entry is shown

`nxs` decides by rule whether an open entry is on the owner's board, from four inputs only: the entries and their threads, the goals, the latest check of each PR entry (see "Checks from the forge"), and the board's rules (see "The board's rules"). The same inputs give the same board on every reader.

An entry whose state is `open` and whose turn is the owner's is **shown**, unless it is **held**. Each held entry names one reason, the first that applies in this order:

| Reason | When |
| --- | --- |
| `merged` | The latest check found the pull request merged; pm marks the entry done |
| `not_checked` | A `pr` entry has no check of its `head` yet |
| `head_moved` | The latest check found another head than `head`: a push since pm posted. pm updates `head` with `nxs board head` when the new head is to be merged |
| `checks_pending` | CI has not finished on `head`: a new run started |
| `checks_failed` | A required check failed on `head` |
| `conflict_base` | The forge reports a conflict with the base branch |
| `conflicts_with` | It changes a path that a shown PR entry of the same repository, earlier on the board, also changes; names that entry's key |
| `lane_busy` | It is a code PR, and its repository's merge lane is full with entries earlier on the board; names them |

`ticket` and `other` entries are never held: they have nothing to check. A held entry is not on the owner's board. The posting pm reads it with its reason in `nxs board list --mine`, which replaces the coordinator telling pm why a card is not shown. A held entry is shown again as soon as its reason is gone, with no step by pm, except for `head_moved`.

**The merge lane.** A PR entry is a **code PR** when it changes a path the repository's rules name as code. Of a repository's code PRs, at most the lane's size (1 by default) are shown at a time: the first on the board. The others are held with `lane_busy`. A PR that changes no code path takes no place in the lane. This is "one Rust PR at a time" as a rule, with "code" in the repository's rules instead of "Rust".

**The expedite lane** (decided by the owner, 2026-12-28, NXS-610). A PR entry is **expedite** when every path it changes is one the repository's rules name as expedite, such as a change to the goals or the factory's rules while they are files. An expedite PR takes no place in the lane, and stands at the top of the board. It is still checked like every PR.

**Conflicts are judged by paths.** Two PR entries conflict when they change a path in common. That is stricter than git, which merges changes to different parts of one file, but it needs no merge on the read path, and the owner never sees two cards one of which breaks the other.

### The order

The board lists the shown entries in this order, which every reader computes the same way:

1. Expedite PRs first.
2. The goal's place: the coordination's goals in focus in their order; then the goals in focus of the repositories' own spaces, by their place and then by repository name; then entries whose goal is not in focus or that serve none.
3. The ticket's priority, `P0` first, unset last (RFC 0002, "Priority").
4. The entry's own priority, `P0` first.
5. `createdAt`, oldest first, then the key.

This is the owner's order of 2026-12-17, extended by RFC 0013's repository goals. *Not taken:* interleaving a repository's goals with the coordination's. That needs an order across spaces that nobody sets, and the coordination's goals are the ones several repositories serve.

A reader that cannot resolve an entry's goal, such as a pm that does not hold another repository's space, sorts it as if its goal were not in focus. The owner's devices and manufakt.io hold every space of the account, and see the full order.

### Checks from the forge

`nxs` reads nothing from the network on the read path (GENESIS.md, principle 3). The forge's state of a pull request comes in as a record, from the forge's own JSON, as the merge gate takes the forge's comments and reviews as files (RFC 0010, "`nxs merge-gate decide`").

**`boardCheck`**, in the coordination space, one object per check, write-once:

| Field | Type | Holds |
| --- | --- | --- |
| `entry` | `nc.link("boardEntry")` | The entry |
| `head` | `nc.string()` | The pull request's head when checked |
| `state` | `nc.oneOf(["open", "closed", "merged"])` | The pull request's state |
| `checks` | `nc.oneOf(["green", "pending", "failed"])` | Every check run on `head` completed with success, neutral or skipped; any still queued or running; or any completed otherwise |
| `mergeable` | `nc.oneOf(["clean", "conflict", "unknown"])` | The forge's answer on a conflict with the base branch |
| `paths` | `nc.string()` | The paths the pull request changes, one per line, both paths of a rename |
| `at`, `by` | `nc.string()` | When and by which member, the stop-gap as above |

Its index `byEntry` on `entry` and `at`, `equal: 1`, gives the latest check. For a stack, the check is of its top, whose CI and paths cover the stack once it is based on the stack below.

`nxs board check <entry> --pull <file> --check-runs <file> --files <file>` reads the forge's JSON: the pull request (`head.sha`, `state`, `merged`, `mergeable`), the check runs of its head (`status`, `conclusion`), and its files (`filename`, `previous_filename`), all pages as one array each. It derives the fields above and writes the record. It never takes `checks` or `mergeable` as a flag, so what it records is what the forge said. `pending` covers the case the coordinator handled as "a new run starts": the card is held until the run ends green.

**Who runs it.** The posting repository's pm, whenever its subscription to the pull request reports a push, a check run or a merge, and once before it posts. A pm that does not run it leaves the board with its last check (see "What it does not do"). The owner chose the posting pm over a workflow on the forge that writes the coordination space (2026-12-28, NXS-610); that workflow can follow once the merge gate moves its judge into the workflow (RFC 0010).

### The board's rules

The values the coordinator applied are rules, so people write them and `nxs` reads them (RFC 0013, "The coordinator's duties go to `nxs`"). They are a new part of `factoryText`, `board-rules`, TOML in a fenced code block as `merge-gate-rules` is (RFC 0013, "The factory texts"). Each factory space holds its own:

```toml
# The repository's factory space
format = 1

[lane]
size = 1                          # code PRs shown at a time
code = ["crates/**", "xtask/**", "model/**", "Cargo.toml", "Cargo.lock"]
expedite = ["factory/**"]
```

```toml
# The coordination's factory space
format = 1

[owner]
time_zone = "Europe/Berlin"
windows = ["07:00-09:00", "12:00-13:00", "18:00-19:00"]
remind_after = 2                  # windows an entry waits before it is overdue
```

Patterns are matched as CODEOWNERS patterns are, with RFC 0006's matcher. A key that is missing takes its default, and so does a space without the part, such as one whose factory space is not built yet: a lane of size 1 in which every PR is code, no expedite paths, and no windows, so no reminders. These defaults hold for any repository, and nothing in them is nexus-flow's own (RFC 0013, "The default factory holds for any repository"). The values above are this repository's and this coordination's, written by the owner at the switch.

### Reminders and the owner's windows

The board says how long each entry has waited, in the owner's working windows:

- **`waitingSince`** is when the entry was last shown with the owner's turn: since it was posted, since the newest reply by a pm, or since it was shown again after a hold.
- **`windowsWaited`** counts the windows that started since `waitingSince`, and is `0` when the rules name no windows.
- **`overdue`** is set when `windowsWaited` reaches `remind_after`.

For a pm, `nxs board list --mine` gives the same counts for its entries where the turn is pm's, so an unanswered "Rückfrage" is overdue to the pm after the same number of windows.

The board shows every entry at once, whatever the time. Windows only count waiting: the owner reads the board when they choose, and a reminder is manufakt.io's to show, from `overdue`. pm's rule that a PR waiting for the owner is ready and green by the start of the next window stays pm's, in CONFIG's merge rule. *Not taken:* holding entries back until a window starts, which hides work the owner might take at another time, and a reminder `nxs` sends, which needs a channel to the owner that `nxs` does not have.

### Learning of an answer without polling

A pm learns of the owner's answer when its copy of the coordination space holds it, as RFC 0009 has a pm learn of a request:

- **`nxs board list --mine`** answers from the local database.
- **`nxs board watch [--mine]`** keeps the database open and syncing, and prints one JSON line per entry at its start (`change: "snapshot"`), then one per change to an entry, reply or check, as it arrives: `change` is `posted`, `state`, `priority`, `reply`, `head` or `check`, with `origin`, the entry as in `list`, and the reply or check the change wrote, or `null`. With `--mine`, only the posting repository's entries.
- **`nxs board watch --once`** exits 0 after the first change that came from another member. A framework that re-invokes a session when a background command exits wakes the pm through it, as RFC 0009's `nxs request watch --once` does.

The line format is the one RFC 0009's adapters read, with the entry in place of the request, so an adapter for one serves both. *Not taken:* a timer that lists the board (polling).

**A follow-up: the relay calls a pm.** A watch wakes only a pm whose session runs. A webhook the pm registers, which the relay calls with no content when the coordination space changes, would wake one that does not run, after which the pm reads with `nxs`. It needs NoCentralDB's and manufakt.io's relays to build and run it, so it is a ticket of its own, outside this RFC, and changes nothing here: the pm still learns what changed from its own copy.

### Commands

All print JSON by default and Markdown with `--md`. `<entry>` is an entry's key or object id.

| Command | Does | Who |
| --- | --- | --- |
| `nxs board post --pr <n> --head <sha> [--stack <n> …] [--ticket <key>] \| --ticket <key> \| --url <url>`, with `--summary <text> --priority <P0..P4> [--goal <goal> \| --no-goal] [--ticket-priority <P0..P4>] [--chat <url>]` | Posts an entry. The kind follows from `--pr`, `--ticket` alone, or `--url`. Refuses `board_goal_required` without `--goal` or `--no-goal` when the ticket's goal cannot be read | a pm or a person |
| `nxs board list [--mine] [--held] [--all]` | The board: the shown entries in order. `--held` adds the held ones with their reasons; `--mine`, the posting repository's open entries, with the turn; `--all`, every entry of every state | every member |
| `nxs board show <entry>` | One entry with its thread and its latest check | every member |
| `nxs board reply <entry> --body <text>` | A reply | a pm or a person |
| `nxs board done <entry> [--comment <text>]` | Done | a person; the posting side for a `pr` or `ticket` entry |
| `nxs board reopen <entry> --reason <text>` | Back to open | a person |
| `nxs board close <entry> --reason <text>` | Closes it | the posting side, or a person |
| `nxs board priority <entry> <P0..P4> [--reason <text>]` | Moves it | a person |
| `nxs board head <entry> <sha> [--stack <n> …]` | A new head to hand the owner, after a push | the posting side |
| `nxs board check <entry> --pull <file> --check-runs <file> --files <file>` | Records the forge's state | the posting side, or a person |
| `nxs board watch [--once] [--mine]` | As above | every member |
| `nxs repository set --ticket-link <template>` | Sets or clears the repository's ticket link (see "The ticket link") | a pm or a person of that repository |

**JSON.** An entry, in `list` and as the head of `show`: `id`, `key`, `kind`, `repository` (RFC 0009's repository), `pr`, `head`, `stack` (a list of numbers), `ticket`, `url`, `link` (the derived link, or `null`), `entry_link` (see "The entry's link", or `null`), `summary`, `goal` (`{id, key, title, position, space}` or `null`), `priority`, `ticket_priority`, `state`, `turn` (`owner`, `pm` or `null` when not open), `shown`, `held` (`{reason, entries}` or `null`), `code`, `expedite`, `waiting_since`, `windows_waited`, `overdue`, `replies` (their number), `chat`, `created_at`, `created_by`, `state_at`, `state_by`, `conflict`. Members are given as RFC 0013's `Person`, a tag and a role, never a member id. `show` adds `thread`, each `{id, kind, body, side, author, at}`, and `check`, the latest check, or `null`. Errors: `no_coordination_space`, `board_change_needs_a_person`, `board_not_your_entry`, `board_goal_required`, `board_transition_not_allowed` (with `state`), `ticket_link_invalid`, and `board_rules_invalid` (with the part and the errors; the defaults apply meanwhile).

### The seam

On an opened `Engine`, each the counterpart of its command (the decision on CLI and library parity stays in force): `board(filter)`, `board_entry(key)`, `board_for_ticket(repository, ticket)`, `board_post(post)`, `board_reply(key, body)`, `board_done(key, comment)`, `board_reopen(key, reason)`, `board_close(key, reason)`, `board_priority(key, priority, reason)`, `board_head(key, head, stack)`, `board_check(key, forge)`, `board_watch(filter)`, with the types `BoardEntry`, `BoardReply`, `BoardCheck`, `BoardPost`, `Held` and `BoardEvent`. A call that acts for the posting side takes the repository it acts for, as RFC 0009's calls do.

### The browser package

`spaceId` is the coordination space the person opened. An account can hold several, one per group of repositories. The page finds them with the existing `spaces()`, which answers each space's `kind`: every entry with `kind: "coordination"` is a board. Each board orders its own entries by its own coordination's goals, and the package merges no boards. Every write runs the same checks as `nxs`, from the same Rust, as a person's device.

**Reads**, each a promise over the local copy:

| Export | Answers |
| --- | --- |
| `board(spaceId, filter?)` | `BoardEntry[]`: the shown entries in the board's order; `filter` is `{ held?, repository?, all? }` as the command's flags |
| `boardEntry(spaceId, key)` | `BoardEntry` with `thread` and `check`, or `null` |
| `boardForTicket(spaceId, repository, ticket)` | The open entries that name that ticket, through `byTicket`, for a ticket card |
| `repositories(spaceId)` | The repository records of a coordination space, each `{ name, left, ticketLink }`, as `nxs repository list`, so a page can label a board by its repositories, since a space has no name (RFC 0009, "Creating it") |
| `goals(spaceId)`, `goal(spaceId, key)` | RFC 0013's, with `Goal.targetDate` (see "A goal's target date") |

```ts
interface BoardEntry {
  key: string;
  kind: "pr" | "ticket" | "other";
  /** The posting repository, by its record's name. */
  repository: string;
  pr: number | null;
  head: string | null;
  stack: number[];
  ticket: string | null;
  /** Shown as plain text; never fetched. */
  url: string | null;
  /** Derived from the repository's origin and `pr` or `ticket`; null when none can be built. */
  link: string | null;
  /** Opens the entry in the relay's browser interface; null without one. */
  entryLink: string | null;
  summary: string;
  goal: { key: string; title: string; position: number | null; space: "coordination" | "repository" } | null;
  /** 0 to 4. */
  priority: number;
  ticketPriority: number | null;
  state: "open" | "done" | "closed";
  turn: "owner" | "pm" | null;
  shown: boolean;
  held: { reason: HeldReason; entries: string[] } | null;
  code: boolean;
  expedite: boolean;
  waitingSince: string | null;
  windowsWaited: number;
  overdue: boolean;
  replies: number;
  chat: string | null;
  createdAt: string;
  createdBy: Person;
  stateAt: string | null;
  stateBy: Person | null;
  conflict: boolean;
  /** Only from `boardEntry`. */
  thread?: { kind: "reply" | "state"; body: string; side: "person" | "pm"; author: Person; at: string }[];
  check?: { head: string; state: "open" | "closed" | "merged"; checks: "green" | "pending" | "failed"; mergeable: "clean" | "conflict" | "unknown"; at: string } | null;
}

type HeldReason = "merged" | "not_checked" | "head_moved" | "checks_pending" | "checks_failed" | "conflict_base" | "conflicts_with" | "lane_busy";
```

**Writes:** `boardDone(spaceId, key, comment?)`, `boardReply(spaceId, key, body)`, `boardPriority(spaceId, key, priority, reason?)`, `boardReopen(spaceId, key, reason)` and `boardClose(spaceId, key, reason)`, each answering the `BoardEntry`. They are what the owner does on the page: "Erledigt", "Rückfrage", a new priority, and undoing a mistaken "Erledigt".

**Changes.** `onChange(listener)` calls `listener(spaceId, changed)` as RFC 0013 has it, and `changed` gains `"board"` for a change to an entry, a reply or a check. A page re-reads the board when `changed` names it.

### The order of delivery

The board ships in four steps. Each step is usable on its own, and manufakt.io's G3 needs the first two.

1. **Goals and entries.** The collections `boardEntry` and `boardReply` with their guards, `nxs board post | list | show | reply | done | reopen | close | priority | watch`, the seam's counterparts, and in the browser package `board`, `boardEntry`, `boardForTicket`, the five writes, `repositories`, and RFC 0013's `goals` and `goal` with the goal's `targetDate` and `nxs goal add | edit --target-date`, which this step ships ahead of the factory space, with the ticket link and `nxs repository set`. Every field of `BoardEntry` is present from this step on, so a page needs no change at step 3. Every open entry with the owner's turn is shown, in the board's order; `held` is present and `null`; `waitingSince` is set, from the posting or the newest reply by a pm; `windowsWaited` is `0` and `overdue` `false` until step 3 reads the windows. pm posts a PR entry only when its head is green and mergeable, as it hands the coordinator a card today.
2. **Changes.** `onChange`'s second argument with `"board"` and `"goals"`, so manufakt.io's page follows the board without polling.
3. **The coordinator's rules.** `boardCheck` and `nxs board check | head`, the holds, the lanes, the conflicts, the expedite lane, `board-rules` with its defaults, and the waiting counts. The part `board-rules` is read from the factory spaces once RFC 0013 builds them, and the defaults apply until then.
4. **The factory switches.** pm's role, FACTORY and CONFIG move from the coordinator to the board, GENESIS names the board, and the coordinator's session ends (see "Migration").

### A goal's target date

The owner's board shows each goal with its date, and every goal the owner sets has one. `goalsGoal` gains one field, an additive change in both kinds of space (NoCentralDB RFC 0005, "The additive-change rule"):

| Field | Type | Holds |
| --- | --- | --- |
| `targetDate` | `nc.string()` | The date the goal is to be reached by, `YYYY-MM-DD`, a calendar day without a time zone; unset for none |

`nxs goal add --target-date <YYYY-MM-DD>` sets it, and `nxs goal edit <goal> --target-date <YYYY-MM-DD>` changes it, with `--target-date ""` clearing it. `nxs` refuses another form with `target_date_invalid`. It follows the rule for a goal's text (RFC 0013, "Goals"): an agent may set it on a goal it adds or on a `proposed` goal, and only a person changes it on any other goal, refused otherwise with `goal_change_needs_a_person`. `nxs goal move` carries it to the coordination goal. A goal's JSON gains `target_date` (the date, or `null`), and RFC 0013's browser interface `Goal` gains `targetDate: string | null`, read by `goals` and `goal` from the board's first step on. It extends that one interface (RFC 0013, "The browser package"); the package has no second goal type. RFC 0013's goal writes take it once they ship (RFC 0013, "The browser package", step 2).

Whether a goal is on course is not stored. A page computes its light from `targetDate`, the date and what it reads of the goal's work, so a stored light could not go stale. *Not taken:* a stored light, which someone would have to keep current; a date with a time, which the owner's goals do not have.

### What nexus-flow needs from NoCentralDB

Nothing new. The collections, links, references, indexes and the change event exist. **R6** turns the author fields into signatures, so that a reader can ignore a `done`, a reopening or a priority a pm signed. A relay that calls a pm is a follow-up, asked of NoCentralDB and manufakt.io in a ticket of its own (see "Learning of an answer without polling").

### Changes to the decided RFCs

When this RFC is decided, these are rewritten to match:

- **RFC 0013:** `factoryText.part` gains `board-rules`; the browser package's goals reads ship in the board's first step, ahead of the factory space; the interface `Goal` gains `targetDate`; `onChange`'s `changed` gains `"board"`; "The coordinator's duties go to `nxs`" points here.
- **RFC 0009:** the coordination space holds the board's collections; the numbering per tag counts entries too; `requestsRepository` gains `ticketLink`, set by `nxs repository set`, and a repository's JSON gains `ticket_link`; a question for the owner still stands in a ticket, and the board is the queue that points to it.
- **RFC 0005:** the numbering per tag in the coordination space counts entries; `goalsGoal` gains `targetDate`, with `--target-date` on `nxs goal add` and `nxs goal edit` and `target_date` in a goal's JSON.
- **RFC 0007:** what waits for the owner is the board.

### Public surfaces this RFC brings

GENESIS.md reserves these for the owner:

- **Commands:** `nxs board post | list | show | reply | done | reopen | close | priority | head | check | watch`; `nxs repository set --ticket-link`; `--target-date` on `nxs goal add` and `nxs goal edit`.
- **JSON output:** the entry, thread and check above; the `nxs board watch` line; the errors above; a goal's `target_date` and the error `target_date_invalid`.
- **Stored formats:** the collections `boardEntry`, `boardReply` and `boardCheck` with their fields and indexes; `ticketLink` on `requestsRepository` and its `{ticket}` template; `targetDate` on `goalsGoal`; the `factoryText` part `board-rules` and its format 1.
- **Library seam:** the methods and types in "The seam".
- **Browser package:** `board`, `boardEntry`, `boardForTicket`, `repositories`, `boardDone`, `boardReply`, `boardPriority`, `boardReopen`, `boardClose`, the types `BoardEntry` and `HeldReason`, `Goal.targetDate`, and `"board"` in `onChange`'s `changed`.

## What it does not do

- **The board is as fresh as the last sync and the last check.** A pm that has not run `nxs board check` since a push leaves a card shown on the old head. The forge's own rules still stop a merge that its required checks do not allow.
- **The person rule is `nxs`'s until R6.** A pm that writes through another client can mark an `other` entry done, reopen an entry or move its priority. A pm marks its own `pr` and `ticket` entries done by design, so it can take such an entry off the board before the owner saw it. The thread shows the changes `nxs` made, and until R6 nothing shows who changed a field. A pm can always close its own entry, so it can take an entry off the board, but never put one above another.
- **A check says what the forge said, through pm.** pm hands `nxs` the forge's JSON. `nxs` derives the result and takes no claim as a flag, but it cannot tell a file pm altered from the forge's answer.
- **Conflicts are judged by paths,** so two PRs that change different parts of one file are held as conflicting, and a conflict git would find in two files that only depend on each other is not seen.
- **An idle pm learns of an answer only when it reads or watches.** A pm whose session is not running hears of the owner's reply on its next start, and nothing escalates an unanswered "Rückfrage" but `overdue`.
- **Every member of the coordination space reads every entry and reply,** the pms of the other repositories included. `chat`, where set, is readable by all of them. Nothing secret or personal belongs in an entry (GENESIS.md, "What it must never do").
- **A link in `url` is shown, never checked.** The board does not verify where it leads.
- **A ticket outside nexus-flow is only a key.** Its goal and priority are what pm copied when it posted.

## Migration

Nothing to migrate in data. The coordinator's queue is a page of its own, not records, and v1 has no board.

The factory moves in step 4 of the order of delivery, after steps 1 to 3 run and this factory's cloud sessions run `nxs` (RFC 0013, "The order of the switch for this repository", step 3):

1. Each pm posts its open cards with `nxs board post`, and checks each PR entry once.
2. The owner writes this repository's and this coordination's `board-rules`, as files before RFC 0013's switch and as factory texts after it.
3. One pull request rewrites pm's role (cards become entries; the coordinator no longer tells pm of the owner's action, `nxs board watch` does), FACTORY and CONFIG (the merge rule's announcements to the coordinator are dropped: the daily note counts pm's own merges), removes `factory/roles/coordinator.md`, and records the switch in a decision file. Where RFC 0013's switch has already run, the same changes are factory proposals the owner accepts.
4. GENESIS names the board as the place where the owner reads what waits for them, in a change the owner writes.
5. The coordinator's session is ended.

Until then, pms keep sending cards to the coordinator, as the owner decided on 2026-12-17.

## Open questions

None. The owner answered the draft's ten questions on 2026-12-28 at 09:41 UTC in NXS-610, and the answers are written into the text above and listed under "Decisions".

## Decisions

The owner answered the ten open questions on 2026-12-28 in NXS-610: question 1 in words of their own, questions 2 to 10 "wie empfohlen" (as recommended).

- **A pm marks its own `pr` and `ticket` entries done; a person marks an `other` entry done; only a person marks a goal reached; every entry has a link a needs-owner ticket can carry** ("Who may write what", "The entry's link"). Decided by the owner, 2026-12-28, verbatim: "Falls Du Tickets meinst, dann kann das ein Agent machen. Ziele müssen von einer Person als erledigt markiert werden; ein \"needs-owner-Ticket\" kann aber einen Deeplink zu dem Eintrag enthalten, so dass ich es im Browser öffnen und den EIntrag als erledigt markieren kann (falls über ein Relay gesynct wird, das eine Browser-Oberfläche hat)." The draft asked who may mark an entry done; the text reads the answer as: a merge and an answered ticket are facts a pm sees, so the posting pm marks those entries done, and what only the owner can confirm stays a person's. Why: the owner's board then empties itself as the work lands, and the owner keeps the last word on goals and on asks only they can confirm. *Not taken:* `done` for a person alone, which the draft recommended; the owner's marks in a space no agent writes.
- **The posting pm feeds the forge's state with `nxs board check`** ("Checks from the forge"). Decided by the owner, 2026-12-28. Why: no new member and no key that writes the coordination space lives in CI. *Not taken, for now:* a workflow on the forge that writes the checks.
- **An idle pm learns of an answer through `nxs board watch --once`; a relay webhook is a follow-up** ("Learning of an answer without polling"). Decided by the owner, 2026-12-28. Why: it needs no change to a relay; `nxs check --quiet` (NXS-571) is the fallback. *Not taken here:* the relay webhook, asked of NoCentralDB and manufakt.io in a ticket of its own.
- **The chat link is stored, readable by every member of the coordination space** ("The entry"). Decided by the owner, 2026-12-28. Why: a field cannot be hidden from other members until NoCentralDB builds personal fields, and manufakt.io shows it on a person's device only. *Not taken:* leaving it out until personal fields exist.
- **The board lives in a coordination space only** ("Where the board lives"). Decided by the owner, 2026-12-28. Why: one queue for the owner, which no coder can write. *Not taken:* boards in repository spaces.
- **The goals reads ship in the board's first step, ahead of the factory space** ("The order of delivery"). Decided by the owner, 2026-12-28. Why: goals need no factory space, and manufakt.io's G3 needs them first. *Not taken:* RFC 0013's order, under which manufakt.io waits for the factory space.
- **pm no longer announces its own merges** ("Migration"). Decided by the owner, 2026-12-28. Why: the daily note counts them, and the board holds only what waits for the owner. *Not taken:* an `other` entry for each.
- **Expedite PRs take no place in the lane and stand at the top of the board** ("Whether an entry is shown", "The order"). Decided by the owner, 2026-12-28. Why: a change to the goals or the rules changes the order of everything else. *Not taken:* expedite PRs ordered by goal.
- **The commands are `nxs board`** ("Commands"). Decided by the owner, 2026-12-28. *Not taken:* `nxs coordination`, the name of the space, which also holds goals and requests.
- **The RFC's number is 0014** (the heading). Decided by the owner, 2026-12-28. Why: the next free number.

## History

- 2026-12-25: published as a draft in #607.
- 2026-12-25: manufakt.io's review for its G3: the ticket link, several boards per account through `spaces()`, `repositories`, every field of `BoardEntry` present from step 1, and the relay webhook as a follow-up, in #607.
- 2026-12-28: the owner's answers to the ten open questions written into the text and under "Decisions" (NXS-610): questions 2 to 10 as recommended; question 1, a pm marks its own `pr` and `ticket` entries done, and every entry has a link for a needs-owner ticket, in #607.
- 2026-12-28: a goal's target date (`targetDate` on `goalsGoal`, `--target-date`, `Goal.targetDate`), read from the board's first step, for manufakt.io's goal dates, in #607.
