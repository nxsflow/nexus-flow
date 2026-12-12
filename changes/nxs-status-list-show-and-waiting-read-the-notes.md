---
type: feature
tickets: [NXS-156]
facade: breaking
---
`nxs status list`, `nxs status show` and `nxs status waiting` read the repository's status notes, each line with what holds now, so the owner sees on an old note which of its questions are answered.

## Problem
Notes could be drafted and stored, but not read back: there was no command that listed the notes, printed one, or said what still waits for the owner.

## Use
- `nxs status list` lists the notes newest day first, 30 by default. `--since` and `--until` take a day (`YYYY-MM-DD`), `--limit <n>` caps the list, `--all` shows corrected notes too, `--all-spaces` reads every repository space this device holds, and `--index` prints one row per note; with `--md` a row is `date · repository · health · headline · <n> waiting`.
- `nxs status show` prints the newest note; `nxs status show 2026-12-08` prints the note of that day, and `nxs status show <id>` any note by its id. It lists the notes it corrects under `corrected`. When a day has two notes that no note corrects, it fails with `ambiguous_note` and names both, so you can pick one by id.
- `nxs status waiting` prints what waits for the owner now: every `waits` line of the newest note that is still open, and every ticket of the owner's queue that no line names. `--all-spaces` reads the newest note of every repository space.

Each line reads its target as it is now: a `waits` line on a ticket closed since prints `"open": false`, and `(answered)` with `--md`. `nxs status write` prints the note the same way. JSON is the default and `--md` prints Markdown; the same local copy prints the same bytes.

For the library: `Engine::status_notes`, `Engine::status_note` and `Engine::status_waiting` return what the three commands print. `NoteTarget::Pr` gained `state` and `on_main`, `NoteTarget::Elsewhere` became a struct variant with the target's state and status, `NoteTarget::Missing` is new, and `StatusNote`, `NoteItem` and `DraftGoal` gained their derived fields.
