---
type: feature
tickets: [NXS-540]
facade: changed
---
The browser package and the library seam gain what a trusted device needs to confirm the account after pairing: the account fingerprint as words, and a check of typed words against it. nexus-flow now builds on NoCentralDB 0.6.0-beta.4.

## Problem
A page or app on a device of the person's account could not show its account fingerprint as words, and could not check words the person typed against it, so it could not take part in confirming the account after pairing.

## Use
In the browser package, `await engine.fingerprintWords()` gives the account fingerprint as 32 words, or `null` while the database waits to be paired. `await engine.fingerprintWordsMatch([{ position, word }, …])` tells whether three or more typed words, at distinct positions counted from 1, are the account's own, ignoring case and surrounding spaces. It resolves `false` while the database holds no account, and rejects with `invalid` for fewer than three words, a repeated position, a position outside 1 to 32, or anything but such a list. Library embedders call `Engine::account_fingerprint_words` and `Engine::account_fingerprint_words_match`.
