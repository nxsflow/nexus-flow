# 2026-12-08 · NXS-310 · Decision NEX-100's pointer to NEX-230 now means NXS-310

- Decided by: coder on NXS-310
- Why: decision 2026-11-29-NEX-100 ("session end refuses while its member holds a space or has unconfirmed writes") says NEX-230 brings the leaving (`Space::leave`) and the wait with `--timeout` for `nxs session end`. NXS-230 was cut narrower: it gave a session member its own relay and made `nxs sync` run as the session. NXS-310 brings the leaving and the wait. So where that decision names NEX-230, read NXS-310. Its refusal now applies to a session with a relay setting only once the wait has timed out, and to a session without one as before.
- Instead of: editing decision 2026-11-29-NEX-100, which the decision log never does; or superseding it, which would drop its refusal, still in force.
- Topics: sessions, sync, decisions
