---
type: feature
tickets: [NXS-363]
---
nexus-flow now builds on NoCentralDB 0.4.0-beta.2, up from 0.2.0-beta.2, and with it on serde_json 1.0.157.

## Problem
nexus-flow was pinned to NoCentralDB 0.2.0-beta.2, and its lockfile held a serde_json older than 1.0.157, with the advisories RUSTSEC-2026-0649 and RUSTSEC-2026-0650 recorded as exceptions.

## Use
Nothing to do in nexus-flow: the `nocentraldb` and `ncdb-relay-server` pins are `=0.4.0-beta.2`, and the lockfile resolves serde_json 1.0.157.
