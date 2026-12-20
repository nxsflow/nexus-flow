# 2026-12-20 · NXS-573 · The setup holds Ctrl-C while nxs waits with the page's hand-off open

- Decided by: coder on NXS-573
- Why: with `join=both` the page's `/pair` request stays open while `nxs` waits for its own pairing. Ending the process on Ctrl-C, as the rest of the setup does, would leave the page with a closed connection, which it reads as a blocked request and answers with the fallback's button, and would leave the request at the relay until it lapses. So during that wait Ctrl-C asks the setup to stop (`cmd/sync/stop.rs`): it withdraws the request, answers the page with 502 and ends with `pairing_expired`, as a withdrawn request is reported. Everywhere else Ctrl-C still ends the process with 130.
- Instead of: Ctrl-C ending the process at once during this wait too.
- Topics: sync, setup, terminal
