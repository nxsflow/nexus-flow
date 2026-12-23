# 2026-12-23 · NXS-578 · A pairing request that no longer waits is lapsed, withdrawn or not waiting

- Decided by: coder on NXS-578
- Why: RFC 0012 lists `pairing-lapsed`, `pairing-withdrawn`, `pairing-answered`, `pairing-not-waiting` and `pairing-declined`, and maps NoCentralDB's kinds onto them once NoCentralDB splits its `PairingExpired` (NOC-1035). NoCentralDB 0.7.0-alpha.15 still has one `PairingExpired` for a request that lapsed, was withdrawn, answered or declined. Until the split, the store tells them apart by what it knows: `PairingDeclined` is declined; `PairingExpired` on a request this side withdrew is withdrawn; on a request past its `until` by this machine's clock it is lapsed; anything else, and `NotAllowed` from `challenge()` or `accept()` (positions there already, or not challenged by this device), is not waiting, with NoCentralDB's message. `pairing-answered` is not produced until NOC-1035. The waits of the scan path (`waitForPairing`) keep `pairing-expired`.
- Instead of: one kind for all of them, which the page cannot word; reading NoCentralDB's message text, which is the same for every case.
- Topics: pairing, nocentraldb, browser
