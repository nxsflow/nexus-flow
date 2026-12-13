# 2026-12-13 · NXS-466 · The guide's golden test runs nxs in process, with file keys and a fake manufakt.io

- Decided by: coder on NXS-466
- Why: the built binary keeps the device's keys only in the system's key store, which a CI machine does not have, so `nxs init` refuses there with `no_key_store`; and `nxs sign-in` needs a browser and manufakt.io. `nxs::run_hosted` is what the binary's `main` runs, so the test runs it with the keys in a file outside the pinned `$HOME`, the data directory where Linux keeps it under that `$HOME`, and the fake manufakt.io of `tests/common/manufaktio.rs`. `git`, `ls` and `cat` run as processes with an empty environment but `PATH` and no git config, so they need no `$HOME` (the source gate in `crates/test-support` keeps `HOME` from being set by hand).
- Instead of: running `CARGO_BIN_EXE_nxs` as a process, which cannot run `nxs init` or `nxs sign-in` on a test machine; or leaving those two commands off the getting-started page.
- Topics: docs, testing, v2
