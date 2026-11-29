# 2026-11-29 · NEX-235 · A retired path whose file is missing is not listed

- Decided by: Carsten
- Why: RFC 0006 gives a retired path the state `retired` only when its file is present, and said nothing of a retired path whose file is missing; the comparator gives it no state and never writes it (decision 2026-11-23). The report of `nxs factory install` leaves it out of `files`: a file that is neither shipped nor present needs no action from anyone, the report keeps the six states the RFC names, and `retired` keeps meaning "a file you may want to delete is here". RFC 0006 says so.
- Instead of: (b) a seventh state such as `retired_missing`; (c) listing it as `retired` whether or not the file is present.
- Topics: factory, install, json, v2
