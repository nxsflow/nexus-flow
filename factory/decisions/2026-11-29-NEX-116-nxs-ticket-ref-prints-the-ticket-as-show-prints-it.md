# 2026-11-29 · NEX-116 · nxs ticket ref prints the ticket as show prints it

- Decided by: coder on NEX-116; provisional until pm or the owner decides the output of `ref`, which v1 did not have (NEX-263)
- Why: RFC 0002 does not say what `nxs ticket ref` prints. Printing the ticket as `show` does, as `nxs ticket work` does (NEX-114), gives the writer every reference with its state for the reader. A removal prints the ticket without that reference. `show --md` lists the references under `## References`, after the work links. Each is one line, `- <kind> <label> (<state>)`, with `<space id>/<object id>` in place of a missing label. That layout is provisional along with the rest of `show --md` (NEX-251).
- Instead of: printing the reference alone, which would leave out the other references the ticket already has.
- Topics: tickets, references, nxs, json, v2
