---
type: feature
tickets: [NXS-540]
facade: changed
---
Confirm the account after pairing: when `nxs sync` pairs a machine into the account manufakt.io names, the person confirms that account on a device they already use. nexus-flow now builds on NoCentralDB 0.6.0-beta.4.

## Problem
After `nxs sync` paired a new machine into the person's account through manufakt.io, nothing asked the person to confirm that account on a device they already use.

## Use
When `nxs sync`'s setup pairs this machine into your account, it shows three words of the account's fingerprint, each with its position, for example `word 7: …`. Type them on a device you already use: your phone, or manufakt.io in a browser that is a device of your account. Then answer `y` if that device confirmed them, or `n` if it did not. On `n`, or if you stop the prompt, the machine leaves that account and nxs says so; to start over, run `nxs sign-out`, then `nxs sync`. The setup's JSON carries `account_check` with `state: "confirmed"`.

Without a terminal, the setup prints `account_check` with `state: "pending"` and the `words` to type, each with its `position`. The machine does not sync until you answer with `nxs account confirm --yes` or `nxs account confirm --no`. Until then, `nxs sync` fails with `account_not_confirmed`, and `--no` leaves the account.

In the browser package, `await engine.fingerprintWords()` gives the account fingerprint as 32 words, or `null` while the database waits to be paired. `await engine.fingerprintWordsMatch([{ position, word }, …])` tells whether three or more typed words, at distinct positions counted from 1, are the account's own; it rejects with `invalid` otherwise. Library embedders call `Engine::account_fingerprint_words` and `Engine::account_fingerprint_words_match`.
