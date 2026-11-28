# 2026-11-28 · NEX-115 · nxs ticket note prints the note as show lists it

- Decided by: coder on NEX-115; the Markdown layout is provisional until the owner answers NEX-251
- Why: RFC 0002 does not say what `nxs ticket note` prints. It prints the note it wrote, with the keys `show` gives each note (`id`, `body`, `reply_to`, `created_at`, `created_by`), so the writer has the id a reply names without running `show`, as `create` prints what it wrote (NEX-110). With `--md` a note is `### <created_at> · <created_by>`, its id and the note it answers, then its text; `show --md` lists the notes that way, oldest first, under `## Notes` after the completion criterion, and leaves the heading out for a ticket without notes.
- Instead of: printing the whole ticket, which grows with every note; or printing the id alone, which no person reads.
- Topics: tickets, nxs, v2
