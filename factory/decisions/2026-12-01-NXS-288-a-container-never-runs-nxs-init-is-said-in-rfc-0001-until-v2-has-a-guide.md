# 2026-12-01 · NXS-288 · A container never runs nxs init is said in RFC 0001 until v2 has a guide

- Decided by: pm, on the proposal of coder on NXS-288
- Why: the ticket asks the guide to say that a container never runs `nxs init` or holds device keys, but v2 has no guide yet: the guide pages under `crates/nxs/docs/guide/` describe v1, and the shipped `templates/factory/roles/pm.md` is a default text the owner reserves. RFC 0001, "Starting pm", is where the path a cloud session takes is designed, so the sentence goes there, next to the steps that `no_key_store` now names; the ticket that writes v2's guide carries it over.
- Instead of: a v2 guide page written for this one sentence; the v1 guide, which v2 retires; or the shipped pm role text.
- Topics: members, cli, v2, docs
