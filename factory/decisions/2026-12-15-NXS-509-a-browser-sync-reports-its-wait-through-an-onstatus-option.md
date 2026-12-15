# 2026-12-15 · NXS-509 · A browser sync reports its wait through an onStatus option

- Decided by: coder on NXS-509
- Why: `onChange(spaceId)` means "the tickets changed, read them again"; sending a status every 250 ms turn through it would make manufakt.io's listener re-read the board each turn and break its signature, while an optional `onStatus` in `sync`'s options belongs to the one sync it reports on and leaves the existing API as it was
- Instead of: passing the status to the `onChange` listeners, or a separate `engine.onStatus(listener)` subscription
- Topics: browser, sync
