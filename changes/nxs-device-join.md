---
type: feature
tickets: [NXS-103]
---
A further device joins the developer's account by pairing, in three commands.

## Problem
A developer could not add a further device to their account.

## Use
On the new device, `nxs device join --request` prints its `invitation`, with `state` `waiting`. On a device already in the account, `nxs device pair <invitation>` pairs it and prints the `answer`, with `state` `paired`. NoCentralDB adds the new device as admin to every space where that device is an admin, and the device writes its role record there, with its own role. On the new device, `nxs device join --answer <code>` completes the pairing and prints its `invitation`, now certified by the account. Each command also prints `member_id` and `account_fingerprint`. A device that already belongs to an account is refused with `conflict`. `Engine::device_join_request`, `Engine::device_pair` and `Engine::device_join_complete` do the same through the library.
