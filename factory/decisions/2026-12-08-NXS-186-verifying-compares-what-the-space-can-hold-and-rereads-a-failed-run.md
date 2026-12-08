# 2026-12-08 · NXS-186 · Verifying compares what the space can hold, and rereads a failed run

- Decided by: coder on NXS-186
- Why: RFC 0008's "Verifying" leaves the details of each check to the engine. A ticket's links are compared only to items v1 holds, the ones that have tickets. A note is compared by body, `createdAt` and `createdBy` on its ticket, leaving out the ticket's first note, the one the move adds with the v1 id. A redacted note is checked by not showing, since an index finds no deleted note, and its record by its `withheld` outcome. A record's payload must be the op's canonical bytes, and its signature must check against the payload where the op is `own` or `verified` and has a signature. A second run that finds a run in `verificationFailed` verifies it again, read-only, and refuses with what it finds. It does not parse the stored report, because neither crate has a JSON reader. The report is written by hand as `{"mismatches":[…]}`.
- Instead of: comparing links to items that have no ticket, which the space can never hold; or parsing the stored report, which needs a new dependency and a Cargo.lock change.
- Topics: migration
