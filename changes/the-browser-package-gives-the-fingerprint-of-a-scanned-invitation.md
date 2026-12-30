---
type: feature
tickets: [NXS-685]
facade: changed
---
The browser package's new `invitationFingerprint(invitation)` gives the fingerprint of a scanned invitation, and `engine.invitation()` now also gives that fingerprint as words, so a person can compare the two screens before a paired browser pairs a new device.

## Problem
A paired browser that scans a new device's invitation, such as a phone reading a computer's QR code, could pair it with `pairThroughRelay` but could not show the invitation's fingerprint, so the person had nothing to compare with what the new device shows. And the waiting device showed its fingerprint only as digits: `fingerprintWords()` gives the account's words, which a device waiting to be paired does not have.

## Use
On the device that shows the invitation, `engine.invitation()` gives `{ invitation, fingerprint, words }`: the fingerprint as twelve blocks of five digits and as its 32 words. On the device that scans it, `invitationFingerprint(invitation)` resolves with `{ fingerprint, words }`, the same text and the same words, without an open database. For a device waiting to be paired this is its own fingerprint, not the account's that `fingerprintWords()` gives once it is paired; a text that is no invitation rejects with `invalid`. Once the person sees the same on both screens, `engine.pairThroughRelay({ invitation, relayUrl, relayToken })` pairs the device, also from a browser that was itself paired into the account. In the facade, `invitation_fingerprint` and `InvitationFingerprint` are new, and `Invited` has the new public field `words: Vec<String>`: code that builds an `Invited` field by field must set it.
