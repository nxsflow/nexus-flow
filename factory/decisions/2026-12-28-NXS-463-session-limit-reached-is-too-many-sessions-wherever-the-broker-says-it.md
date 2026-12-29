# 2026-12-28 · NXS-463 · session_limit_reached is too_many_sessions wherever the broker says it

- Decided by: coder on NXS-463
- Why: RFC 0011 has the role session's `nxs sign-in --device --grant` report the cap as `too_many_sessions`, while CEN-75's contract lists `session_limit_reached` among the errors of pm's confirmation. Both calls map it to `too_many_sessions`, so the code means the same wherever the broker sends it. Any other refusal of a code under pm's grant is `forbidden` and names `nxs sign-in --grant`; pm's confirmation refused with `invalid_grant` or `invalid_scope` is `forbidden`. A role session's `sign-in.keys` records the grant its code was asked under (`pm_grant`), so a refresh refused once pm's grant ended, and a code that ended, name `nxs sign-in --device --grant` as the way back.
- Instead of: the code at one of the two calls only; `io` for the broker's refusals of a grant code.
- Topics: manufaktio, sessions, errors
