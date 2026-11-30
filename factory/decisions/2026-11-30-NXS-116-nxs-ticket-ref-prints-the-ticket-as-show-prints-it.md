# 2026-11-30 · NXS-116 · nxs ticket ref prints the ticket as show prints it

- Decided by: Carsten, on NXS-116 (2026-11-30), as pm recommended
- Why: RFC 0002 did not say what `nxs ticket ref` prints, and v1 had no `ref`, so the NEX-263 rule did not answer it. `ref` prints the ticket the way `show` prints it, as `create` and `work` already do, so the writer sees every reference with its state for the reader. A removal prints the ticket without that reference. RFC 0002, "References out of the space", now says so.
- Instead of: (b) printing only the reference that was written, which would leave out the ticket's other references.
- Topics: tickets, references, nxs, json, v2
