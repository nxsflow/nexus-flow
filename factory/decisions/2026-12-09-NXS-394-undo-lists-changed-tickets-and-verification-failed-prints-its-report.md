# 2026-12-09 · NXS-394 · --undo lists the changed tickets, and verification_failed prints the run's report

- Decided by: Carsten (on NXS-394, 2026-12-09)
- Why: RFC 0008 asked for both outputs but gave them no shape. The report of `nxs migrate --undo` lists every deleted ticket that a member other than the migration member changed, as `{ "kind": "changed_after_move", "ticket": "<v2 key>", "v1": "<v1 id>", "members": [...] }`, ordered like every other entry and only with `state` `undone`. A refusal with `verification_failed` prints the run's whole report beside the error, `{ "error": {code, msg}, "report": {...} }`, with the refusal's exit code; with `--md` the mismatches follow the error as a table (RFC 0008, "Rolling back", "What the move reports").
- Instead of: a `details` field on every error, which would change RFC 0001's error object for one command; leaving the list out of `--undo`'s report.
- Topics: migration
