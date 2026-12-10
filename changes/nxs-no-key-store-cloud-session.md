---
type: feature
tickets: [NXS-288]
---
When `nxs init` finds no key store, as in a cloud container, its `no_key_store` error now says what to do instead.

## Problem
In a cloud container, `nxs init` failed with `no_key_store` and did not say how a cloud session joins.

## Use
A container is never a device. Run `nxs init` on your own device, then `nxs session start --role pm --pairing` in the session, `nxs member pair <request>` on the device, and `nxs session complete-pairing <response>` in the session.
