# 2026-12-08 · NXS-372 · Member remove deletes the ad-hoc space it empties

- Decided by: Carsten (option A)
- Why: `nxs member remove` deletes a role session's ad-hoc space when the removed session was its only member besides the admin; the request copies go with it, and the repository space keeps the originals. pm then holds no ad-hoc space whose last admin it is, so `nxs session end` (NXS-310) ends it cleanly; that refusal stays as a guard. Written into RFC 0001. Built by NXS-374.
- Instead of: `session end` deleting the ad-hoc spaces it is the last admin of, which makes ending a session delete things and cuts a running role session off from its role record; handing the admin role to the device that added the session, which needs that device at the end and leaves spaces nobody cleans up.
- Topics: sessions, members, ad-hoc-spaces
