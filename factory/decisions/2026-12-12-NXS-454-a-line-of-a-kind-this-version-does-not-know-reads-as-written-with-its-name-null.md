# 2026-12-12 · NXS-454 · A line of a kind this version does not know reads as written, with its name null

- Decided by: pm, on the coder's proposal (NXS-454)
- Why: RFC 0007 ("`statusItem`") says an old reader shows an unknown kind as written. Point 11 of 2026-12-12-NXS-156-the-shapes-of-nxs-status-list-show-and-waiting.md left such a line out because `ItemKind` could not hold one. This decision gives the shapes of the line now that it can.
  1. The seam reads such a line as `ItemKind::Unknown(Option<String>)`. Its position, text and target are read as stored, the way any line's are, and `open` is `None`.
  2. The name is `None` and prints as `"kind": null` until NoCentralDB keeps an unknown `oneOf` option (NOC-940). Under this version's lock, NoCentralDB 0.5.0-beta.2 reads an option the lock does not declare as unset, so the reader cannot know the name. Once the SDK keeps the option, the name reads as `Some` and prints as written. A database a later version opened last is the exception: while this version rebuilds its view, a read still meets the view the later lock folded, and the name prints as written then.
  3. Such lines sort after the five known kinds, then by position. In Markdown they come last, under `## Of a kind this version does not know`, with one bullet per line as for any kind.
  4. `Engine::status_write` refuses `ItemKind::Unknown` with `unknown_kind`, which `nxs` reports as `validation`: a reader cannot write a kind it does not know.
  5. Such a line never waits for the owner, so `nxs status waiting` and `list --index` never count it.
  6. Facade: breaking. `ItemKind` gains a variant and loses `Copy`, `ItemKind::as_str` becomes `name() -> Option<&str>`, and `StatusError` gains `UnknownKind`.
- Instead of: a fixed name such as `"unknown"` (it could collide with a real later kind); leaving the line out until the SDK keeps the option; counting such a line as waiting.
- Topics: status, nxs, json, seam
