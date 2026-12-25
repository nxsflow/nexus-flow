---
type: internal
tickets: [NXS-627]
---
The test browser that pairs a new device into the account now catches up first, so the new device joins every space of the account in the pairing itself; `catch_up`'s doc names the limit of its two-second quiet period, which stays until NoCentralDB tells an app which spaces the account holds.
