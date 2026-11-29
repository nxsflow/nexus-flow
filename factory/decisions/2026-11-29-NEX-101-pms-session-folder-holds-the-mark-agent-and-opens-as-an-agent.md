# 2026-11-29 · NEX-101 · pm's session folder holds the mark agent, and every open of it opens an agent

- Decided by: Carsten (NEX-265)
- Why: the SDK takes a member's kind from the open options, not from the database (NEX-98), and pm is an agent paired into the commissioner's account while a role session is a sub-agent. `nxs session start --role pm --pairing` writes an empty file `agent` into `sessions/<session id>/` before it opens the database for pairing (`OpenOptions::pairing().agent()`), and `NXS_SESSION` and `Engine::as_session` open a session whose folder holds it with `agent()`, every other one with `sub_agent()`. The session still runs while `db/` and `member.keys` exist; `nxs session end` removes the mark with the folder. RFC 0001, "The local data on disk", names the mark.
- Instead of: keeping the layout and waiting for an SDK accessor for a database's own kind; reading the kind from the key file, which the SDK does not expose.
- Topics: storage, sessions, nocentraldb, v2
