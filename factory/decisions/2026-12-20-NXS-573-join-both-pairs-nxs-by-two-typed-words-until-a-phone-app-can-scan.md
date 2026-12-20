# 2026-12-20 · NXS-573 · join=both pairs nxs by two typed words through the account's mailbox until a phone app can scan

- Decided by: pm
- Why: no phone app of the account exists yet that could scan a QR code, so a QR code would offer the person a way that leads nowhere and needs a new dependency; the request to the account's mailbox, answered in `nxs member requests` or on manufakt.io's requests page, works today. `setup.way` is `words`, and the scan comes beside the words as a choice with NXS-386.
- Instead of: the QR code as the default with the words offered on a key, as RFC 0012 had it, which the SDK cannot run at once (one wait or request per database) and which no app could answer yet.
- Topics: sync, pairing, setup
