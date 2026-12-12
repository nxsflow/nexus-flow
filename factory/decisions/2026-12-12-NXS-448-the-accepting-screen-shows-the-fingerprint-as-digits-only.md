# 2026-12-12 · NXS-448 · The accepting screen shows the fingerprint as digits only

- Decided by: pm, applying the owner's decision NOC-607, which the owner reaffirmed on 2026-12-12 ("NOC-607 stays")
- Why: on a request without a scan, the person types two of the fingerprint words from the new device's screen or the session's conversation; if `nxs member requests` showed the words beside the positions, they could be copied from the accepting screen, which empties the check. So it shows the digits only, for a device's request and a session's alike; RFC 0001 "Pairing through the relay" and RFC 0011 "The person accepts" say so, in #482.
- Instead of: digits and words on the accepting screen, as RFC 0011 first said.
- Topics: pairing, security, cli
