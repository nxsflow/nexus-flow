---
type: breaking
tickets: [NXS-578]
facade: breaking
---
Pairing by two typed words now goes by challenge and answer: the device of your account that answers a request draws two positions, the new device or session shows only its two words at them, and you type those two words on the device that drew them. No fingerprint is shown or compared any more.

## Problem
A request to join your account showed its fingerprint on both sides: 32 words on the new device or in pm's session, and 60 digits on the device that accepted. NoCentralDB's relay protocol changed (NoCentralDB 0.7), and a device on the new relay can no longer accept a request the old way.

## Use
On a device of your account, run `nxs member requests`. It shows each request with the member that asks and when it lapses; press Enter to answer it. It then names two positions, and the new device's screen, the session's conversation, or the browser page shows the two words at those positions. Type them, separated by a space. A word that does not match names its position and how many tries are left; the third pair that does not match declines the request.

When a pm session asks and the repository has `factory/roles/pm.md`, accepting it in `nxs member requests` also adds pm to its spaces, as `nxs member add --role pm` did from its invitation: admin of the repository space, writer of the coordination space, and reader of an ad-hoc space created for it, each with pm's role record and ticket tag. The answered line lists those `spaces`, and no `nxs member add` follows. In the browser package, an incoming request's `accept(words, { spaces: [{ space, role }] })` adds an agent to the spaces named on the same click. `engine.addSession(request, answers, { spaceId, role: "pm", sessionName })` adds a pm session in one step: to the repository space as admin and to its ad-hoc space as reader, with its `pm` role records, which now carry `added` and `sessionName`.

On a new machine, `nxs sync` waits until one of your devices answered its request, then shows the two words to type there. `nxs session request-pairing` prints a `challenged` line with `positions` and `words` once a device of the account drew them.

## Migration
Update every device and `nxs` you pair with at the same time: a device on this release cannot answer a request from an older `nxs`, and the other way round. `nxs member requests` lists `member` instead of `fingerprint` in its JSON, and prints `member` for every answered request. `nxs session request-pairing`'s `waiting` line no longer carries `fingerprint` and `fingerprint_words`. In the browser package, `requestPairing`'s request gives `challenged()` instead of `words` and `fingerprint`, an incoming request gives `challenge()` as a promise instead of its positions, and these calls reject with `pairing-lapsed`, `pairing-withdrawn`, `pairing-not-waiting`, `pairing-declined` or `wrong-word` (with `position` and `triesLeft`). In the browser package, an incoming request's `accept` resolves with `{ added }`, the spaces the member was added to, instead of nothing. Library embedders: `PairingRequest::challenge` is async, `fingerprint()` is gone, `PairingRequest::member` and `PairingEvent::Challenged` are new, `PairingRequests::prepare` prepares a pm session's spaces before it is challenged, and `Answered` has `spaces`.
