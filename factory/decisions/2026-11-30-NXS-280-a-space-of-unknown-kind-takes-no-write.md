# 2026-11-30 · NXS-280 · A space of unknown kind takes no write, refused with space_kind_unknown

- Decided by: coder on NXS-280
- Why: RFC 0001 (decided by the owner, NXS-225) refuses "a write into a space whose kind the store cannot read" with `space_kind_unknown`. Once `spaceMember` is allowed in every kind of space, NEX-95's rule that such a space takes the writes every kind allows would let a `spaceMember` record into it; the store now refuses every write there, and the marker, which only the creation of a space writes, never goes through this check.
- Instead of: keeping NEX-95's rule, which would let a `spaceMember` record into a space the store cannot place.
- Topics: spaces, store, error-codes
- Supersedes: 2026-11-23-NEX-95-a-space-of-no-known-kind-takes-only-writes-every-kind-allows.md
