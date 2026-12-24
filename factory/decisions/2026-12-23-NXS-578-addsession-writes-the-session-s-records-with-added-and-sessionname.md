# 2026-12-23 · NXS-578 · addSession writes the session's records with added and sessionName

- Decided by: coder on NXS-578, on pm's brief (2026-12-23)
- Why: RFC 0012 puts `engine.addSession(request, answers, { spaceId, role: "pm", sessionName })` in the browser package. It accepts the pm session's request with the repository space as admin and pm's ad-hoc space as reader (NoCentralDB NOC-1004), then writes the session's `pm` role records with `added` and `session_name` (RFC 0011, "The role record").
  - The browser goes through the same store code as `nxs member requests` (`members::session`; `memory_pairing::add_session`; `Engine::add_session` on the seam), so both write the same records. The ad-hoc space is the one a failed request left empty, or a new one. No role file is read, since the browser has no working tree.
  - `spaceMember` gains the fields `added` and `sessionName` (model version 19, an additive change ncdb checked). RFC 0011 names the field `session_name`, but NoCentralDB refuses that name: a field name takes ASCII letters and digits only. So it is stored as `sessionName`, and RFC 0011's name stays the one its JSON output uses.
  - `added` is RFC 3339 in UTC to the second, as a ticket's `createdAt`.
  - The browser writes both fields in both spaces, as pm asked; RFC 0012's table names them only for the repository space's record.
  - `nxs member requests` writes `added` and leaves `sessionName` unset, since the device does not know the name the session's sign-in showed.
  - A wrong word rejects with `wrong-word` and leaves the request open. Options that are not `{ spaceId, role: "pm", sessionName }`, with a sessionName that is not empty, reject as `invalid` before anything is answered.
- Instead of: a second implementation in the browser package, whose records could drift from `nxs`'s; the field name `session_name`, which the model cannot hold; writing `sessionName` in the repository space alone, which leaves the session's ad-hoc record without the name pm asked for.
- Topics: pairing, members, browser, model
