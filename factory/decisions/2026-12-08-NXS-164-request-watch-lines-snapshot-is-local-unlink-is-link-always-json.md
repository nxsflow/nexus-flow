# 2026-12-08 · NXS-164 · `nxs request watch`: a snapshot line is local, an unlink is a `link` change, the lines are always JSON

- Decided by: pm
- Why: RFC 0009 fixed the line `{change, origin, request, entry}` but not its edges. A `snapshot` line comes from the member's own database, so `origin: "local"`. An unlink is `change: "link"` with the request the ticket left and `entry: null`, since `link` is the only link change the RFC lists. Adapters read one format, so the lines are JSON with `--md` and in a terminal too. Written into RFC 0009, "Public surfaces this RFC brings".
- Instead of: `origin: null` for a snapshot; a separate `unlink` change; text lines under `--md`.
- Topics: requests, watch, json, adapters
