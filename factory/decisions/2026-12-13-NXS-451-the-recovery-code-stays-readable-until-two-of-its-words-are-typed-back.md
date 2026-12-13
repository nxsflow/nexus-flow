# 2026-12-13 · NXS-451 · The recovery code stays readable until two of its words are typed back

- Decided by: owner
- Why: a person who closed the terminal before writing the words down can still get them, and the code leaves the device only after the person proved they hold it. `nxs account recovery-code` shows it again on every run until the person types two of its words back (the SDK's `RecoveryCode::confirm`, NOC-502). The cost: until then, whoever can run `nxs` on that device in a terminal can read it. Option (a) of question 1. RFC 0001, "Recovering an account and removing a lost device".
- Instead of: (b) showing it strictly once, which loses the account for good when the words were not written down; (c) also ending the showing after a set time, a rule the SDK does not know.
- Topics: pairing, recovery, rfc
