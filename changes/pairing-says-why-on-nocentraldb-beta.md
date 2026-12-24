---
type: feature
tickets: [NXS-625]
facade: breaking
---
nexus-flow now runs on NoCentralDB 0.7.0-beta.1 from crates.io, and pairing says which word was wrong, how many tries are left, and why a request ended.

## Problem
On NoCentralDB's alpha, nexus-flow guessed a wrong word's position from the text of NoCentralDB's message and counted the tries itself, and it could not tell a request another device had already answered from one that no longer waited for other reasons. A person saw "the pairing request waits no more for this device" where the asking side had withdrawn the request, and a lapsed or withdrawn wait read as "it lapsed, was withdrawn, or the other device no longer waits".

## Use
Nothing to set up. A wrong word in `nxs member requests` or the browser package reads "word 17 does not match; 2 of 3 tries left, and the request stays open", with the position among the 32 words and the tries left NoCentralDB counts. A request that ended says why: it lapsed after 10 minutes, the asking side withdrew it, another device of the account already answered it, or the other device no longer waits for an answer from this account. `nxs session request-pairing`, `nxs device join` and the browser's waits name the same reason in their message. The browser package rejects a request another device answered with the new kind `pairing-answered`. The error codes of `nxs` (`pairing_expired`, `pairing_declined`, `validation`) and the shape of every JSON line stay as they were. For an embedding consumer of `nexus-flow-facade`, `PairingError::Expired`, `SessionError::Expired` and `DeviceJoinError::Expired` carry `reason: Option<PairingClosed>`, and `PairingError` and `PairingRequestsError` gain `Answered` (and `PairingRequestsError` `Withdrawn`).
