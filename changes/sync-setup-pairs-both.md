---
type: feature
tickets: [NXS-573]
facade: changed
---
`nxs sync` now sets up sync when neither this machine nor the browser is a device of your manufakt.io account yet: it joins your account first, confirmed with two typed words on one of your devices, and then adds the browser, in one run.

## Problem
On a new machine with a browser that had never been paired, `nxs sync` stopped with a validation error once you signed in, and you had to pair the machine by hand and then run `nxs sync` again.

## Use
Run `nxs sync` and sign in as before. When your account already has devices and neither this machine nor the browser is one of them, nxs shows 32 words and says: "Your account already has devices. On one of them, run nxs member requests and type the two words it asks for." Once you typed them there, nxs adds the browser to your account and tells the page, which shows your spaces. Ctrl-C stops the wait. A request that lapses or is stopped ends the run with `pairing_expired`, one declined on your device with `pairing_declined`, and the page says that nxs paired nothing. Embedders of `nexus-flow-facade` get `Engine::device_request_pairing`, which posts a native device's request to the account's pairing mailbox and waits for its answer.
