# 2026-11-29 · NEX-263 · An output the RFC does not name follows v1, where v1 had the command

- Decided by: Carsten
- Why: RFC 0002 names commands but often not their JSON, and v1's `nxf` had most of them with a fixed shape. The owner chose v1's shape every time he was asked (NEX-256 for `list`, NEX-260 for `archive`), and agents already read those shapes. So, as a standing rule: where an RFC names a v2 command and leaves its output open, and v1 had that command, the output follows v1's shape, with keys in place of v1's ids and the record the RFC gives. pm checks each case against v1's code and writes the shape into the RFC with the PR that builds it. Anything v1 did not have, and any departure from v1, still goes to the owner. RFC 0002, "Commands, JSON and the seam", and its Decisions say so.
- Instead of: (b) asking the owner once per command.
- Topics: tickets, json, cli, process, v2
