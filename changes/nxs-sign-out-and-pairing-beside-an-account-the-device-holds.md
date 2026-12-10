---
type: feature
tickets: [NXS-408]
facade: breaking
---
`nxs sign-out` signs a device out of manufakt.io, and `nxs device join --request --leave-account` pairs a device that already holds an account of its own into the person's account, beside the old one.

## Problem
A device signed in to manufakt.io could not be signed out again. A device that had created an account of its own before it learned that the person's manufakt.io account already had one could not pair into that account: `nxs device join` refused it without saying what to do, and a `refused` from manufakt.io's relay did not say why.

## Use
Run `nxs sign-out`. It revokes the refresh token at the broker when it can reach it, removes it from the key store, and prints `stage`, the stage it signed out of (`null` when the device was not signed in); the device's database and account stay as they are. When `nxs sign-in` reports `account: "pair"` with `left_behind: true`, `nxs device join --request` refuses with `conflict` and names the account that would stay behind; run `nxs device join --request --leave-account` to pair beside it, then complete the pairing as usual with `nxs device pair` and `nxs device join --answer`. The new database goes into `device-2/` (the next free number) beside the untouched `device/`, and `nxs` opens the newest from then on. When `nxs sync` fails with `refused` because manufakt.io knows another account of the person, its message says to run `nxs sign-in`. Library embedders call `Engine::device_join_leave_account`; `DeviceJoinError::InAccount` now carries the `identity` of the account the device holds.
