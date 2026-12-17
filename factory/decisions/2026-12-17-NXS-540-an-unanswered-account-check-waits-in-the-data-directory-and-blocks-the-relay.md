# 2026-12-17 · NXS-540 · An unanswered account check waits in the data directory and blocks the relay

- Decided by: pm (answers on the ticket); where it is kept, coder on NXS-540
- Why: a run without a terminal has nobody to ask, so the check must outlive the process until `nxs account confirm --yes|--no` answers it, and every command that would reach the relay meanwhile refuses with `account_not_confirmed`
- Instead of: asking only in a terminal, or keeping the check in `device.toml` through the store
- Topics: sync, pairing, cli
