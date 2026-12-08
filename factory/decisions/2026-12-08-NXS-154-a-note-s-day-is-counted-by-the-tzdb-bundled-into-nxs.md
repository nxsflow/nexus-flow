# 2026-12-08 · NXS-154 · A note's day is counted by the tzdb bundled into nxs

- Decided by: pm, on coder's proposal
- Why: `nxs status draft` turns `until` into the day in an IANA zone, and `nxs status write` checks that a note's zone is a known IANA zone (RFC 0007, "Writing a note"). The storage crate uses `jiff`, pinned to an exact version, without its default features and with the features `std` and `tzdb-bundle-always`. Its time zone database is compiled into the binary, so the day depends on the binary and not on the machine: the same copy, period and options give the same draft on every machine. A newer tzdb arrives with a newer `nxs`. Both commands look up a zone through `status::period::time_zone`.
- Instead of: `chrono-tz`, which gives the same result with a larger build; the machine's own zoneinfo, under which two machines can count the same instant on different days.
- Topics: status, dependencies, time
