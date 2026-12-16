# 2026-12-16 · NXS-527, NXS-510 · An agent session's identity lasts as long as its cloud container

- Decided by: Carsten (2026-12-16, on NXS-527, comment of 11:32 UTC: "I agree. "A" for now")
- Why: RFC 0011's design stands for a session's identity: each container is a new member with keys made in it, it signs in and pairs again, and nothing secret leaves the container; a session's access lasts as long as its container, and no longer (RFC 0012, "Long-running sessions"). How long its sign-in lasts within the container is decided apart: DPoP with a longer cap (2026-12-16-NXS-531-rfc-0012-sync-is-set-up-in-one-flow-as-the-owner-answered-its-open-questions.md), which replaces the 12-hour cap of this option.
- Instead of: (B) keeping the member key across containers as a secret of the cloud environment; (C) B with a longer broker grant.
- Topics: sessions, auth, manufaktio, members
