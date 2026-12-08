# 2026-12-05 · NXS-342 · Every role session has an ad-hoc space where it reads its role record

- Decided by: Carsten (NXS-339, question 7, comment of 2026-12-05 22:37 UTC)
- Why: one space per session holds everything pm gives it: the session's role record and the copies of the requests its tickets wait for. pm creates it at `nxs member add`, is its admin, adds the session as a reader, and writes the role record there as well as in the repository space; `nxs prime` reads the role and ticket from the ad-hoc space only. pm removes the session from it when it archives the session. Written into RFC 0001, RFC 0003 and RFC 0009.
- Instead of: an ad-hoc space only for a session whose tickets wait for a request; the role record in the repository space alone.
- Topics: members, roles, sessions, prime
