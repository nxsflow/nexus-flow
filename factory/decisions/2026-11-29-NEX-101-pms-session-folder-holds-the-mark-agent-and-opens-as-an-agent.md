# 2026-11-29 · NEX-101 · pm's session folder holds the mark agent, and every open of it opens an agent

- Decided by: coder on NEX-101
- Why: the SDK takes a member's kind from the open options, not from the database (NEX-98), and pm is an agent paired into the commissioner's account while a role session is a sub-agent. `nxs session start --role pm --pairing` writes an empty file `agent` into `sessions/<session id>/` before it opens the database for pairing (`OpenOptions::pairing().agent()`), and `NXS_SESSION` and `Engine::as_session` open a session whose folder holds it with `agent()`, every other one with `sub_agent()`. The session still runs while `db/` and `member.keys` exist; `nxs session end` removes the mark with the folder.
- Instead of: reading the kind from the key file, which the SDK does not expose; or a field in a settings file of the session, which would be a second format to read for one bit.
- Topics: storage, sessions, nocentraldb, v2
