---
type: feature
tickets: [NXS-573]
---
`nxs sync` now sets up sync when neither this machine nor the browser is a device of your manufakt.io account yet: it joins your account first and then adds the browser, in one run.

## Problem
On a new machine with a browser that had never been paired, `nxs sync` stopped with a validation error once you signed in, and you had to run `nxs device join` first and then `nxs sync` again.

## Use
Run `nxs sync` and sign in as before. When your account already has devices and neither this machine nor the browser is one of them, nxs shows its invitation in the terminal and waits until one of your devices confirms this machine. Then it adds the browser to your account and tells the page, which shows your spaces. Ctrl-C stops the wait; a wait that lapses, is declined or is stopped ends the run with `pairing_expired` or `pairing_declined`, and the page says that nxs paired nothing.
