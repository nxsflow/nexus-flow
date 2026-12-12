# 2026-12-12 · NXS-448 · The invitation's full fingerprint is `fingerprint` and `fingerprint_words`

- Decided by: coder on NXS-448 (two-way door, as pm's comment on NXS-387 left the key name and form to the RFC section)
- Why: `nxs device join --request` and `nxs device pair` print the invitation's fingerprint so both screens can be compared: `fingerprint` is the SDK's `Fingerprint` as it displays, 60 digits in twelve blocks of five separated by spaces, and `fingerprint_words` its 32 words as an array, in the list's own capitals. `account_fingerprint` keeps its meaning, the account the device is in, so the new key carries no `account_` prefix: a waiting device's invitation fingerprint is its member's own.
- Instead of: one string of digits only; the words joined into one string; reusing `account_fingerprint`, which is `null` on a waiting device.
- Topics: pairing, cli, json
