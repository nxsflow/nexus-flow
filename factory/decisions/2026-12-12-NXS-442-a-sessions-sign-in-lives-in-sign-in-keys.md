# 2026-12-12 · NXS-442 · A session's sign-in lives in sign-in.keys in its folder, readable by its user alone

- Decided by: Carsten (2026-12-12, on NXS-442, RFC 0011 open questions 1, 2 and 4 to 7: "Ich stimme den Empfehlungen zu")
- Why: a container has no key store, the file has the same protection as member.keys and dies with the container, and each nxs command is a process of its own; refreshes are serialized by a lock beside it (RFC 0011, "Where the tokens live").
- Instead of: the tokens inside member.keys, whose format is the SDK's; the tokens only in an nxs sync --watch process that every other command would need.
- Topics: manufaktio, auth, sessions, storage
