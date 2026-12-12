# 2026-12-12 · NXS-456, NXS-442 · A session's ad-hoc space is its role's, and holds its role record for prime

- Decided by: Carsten (NXS-339, question 7, comment of 2026-12-05 22:37 UTC; narrowed by RFC 0011, decided on NXS-442 on 2026-12-12); recorded by coder on NXS-456 on pm's ruling
- Why: what NXS-342 decided still holds for the role record and `nxs prime`: every role session, and pm, is a reader of an ad-hoc space where the member that added it writes its role record as well as in the repository space, and `nxs prime` reads the role and ticket from that record only. The space is no longer one per session but the ad-hoc space of the session's role, reused by every session of that role (2026-12-12-NXS-442-one-ad-hoc-space-per-role-and-member-remove-keeps-the-space-it-empties.md), and `nxs prime` finds the session's own record there by its member id. Written into RFC 0001, RFC 0003 and RFC 0009.
- Instead of: NXS-342's reading of one ad-hoc space per session; the role record in the repository space alone.
- Topics: members, roles, sessions, prime, ad-hoc-spaces
- Supersedes: 2026-12-05-NXS-342-every-role-session-has-an-ad-hoc-space-where-it-reads-its-role-record.md
