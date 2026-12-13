# 2026-12-12 · NXS-448 · Recovery is nxs account recovery-code, nxs device recover and nxs device remove

- Decided by: coder on NXS-448 (two-way door, in RFC 0001 "Recovering an account and removing a lost device"; where the code may pass and how long it stays readable are owner questions there)
- Why: the code belongs to the account, so showing it is an `account` verb, while recovering onto a device and removing a lost one act on the account's devices and sit beside `device join` and `device pair`; `nxs member remove` stays the per-space removal. `nxs init` and `nxs sign-in` report `recovery_code_waiting`, so the first device says once per run that a code waits. `nxs device remove` prints `{member, removed, ask_admins}` from the SDK's `Removed`; `nxs device recover` prints the shape of `nxs device join --answer` with `state: "recovered"`.
- Instead of: `nxs member remove --lost`, which mixes the account's removal with a space's; printing the code in `nxs init`'s output.
- Topics: recovery, accounts, cli, json
