# 2026-12-12 · NXS-448 · nxs member requests accepts only interactively, and never shows the fingerprint words

- Decided by: coder on NXS-448 (two-way door, in RFC 0001 "Pairing through the relay")
- Why: the SDK picks the two positions anew for every list (`IncomingPairing::challenge`) and accepts only with the object that holds them, so a list in one run and an accept in another cannot match; the command therefore asks for the words when stdin is a terminal and only lists, as a JSON array of `{kind, fingerprint, posted_at, until}`, otherwise. It shows the fingerprint as digits and never the words, which the person types from the new device's screen: words shown on both screens would let the check be copied from the wrong one. It accepts device requests; an agent's is RFC 0011's.
- Instead of: `--accept <request> <word> <word>` flags; showing the words beside the digits; accepting agent requests here.
- Topics: pairing, cli, security
