# 2026-12-08 · NXS-367 · Local time is chrono's `Local`, and the zone is an argument of the time helper

- Decided by: coder on NXS-367
- Why: the standard library cannot read the local zone, and chrono 0.4 with `clock` is already in Cargo.lock (NXS-105). `Style::local` tells an instant to the minute in chrono's `Local` (`TZ` when set, else the system's zone); `Style::local_in` takes a `Zone`, so a test names a fixed offset and pins the screen in any zone CI runs in. The zone is an argument and not a field of `Style`, which every command module's tests build as a literal
- Instead of: a `zone` field on `Style` or `Terminal`, which would change the tests of every other command module; reading `/etc/localtime` by hand
- Topics: cli-output, nxs, dependencies
