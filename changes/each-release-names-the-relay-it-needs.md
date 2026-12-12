---
type: feature
tickets: [NXS-445]
---
Every beta and stable now names the relay it needs in `release-notes/index.json`: the exact
`ncdb-relay` version it was built and tested with, and the wire protocol that version speaks.

## Problem
A team that runs its own relay, or a service that hosts one, had to read nexus-flow's source to
find out which ncdb-relay a release works with. Nothing told it when its relay fell behind.

## Use
Read the release's entry in `release-notes/index.json` on `main`:

```json
{"version": "0.700.0-beta.1", "stage": "beta", "tag": "v0.700.0-beta.1", "date": "2026-12-12",
 "relay": {"ncdb_relay": "0.5.0-beta.1", "protocol": 1}}
```

A relay older than `ncdb_relay`, or one that speaks another protocol, does not serve that release.
The value never changes once a release is published, and a stable carries the value of its beta.
