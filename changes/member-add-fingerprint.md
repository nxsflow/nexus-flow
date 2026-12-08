---
type: feature
tickets: [NXS-257]
---
`nxs member add` adds a device of another developer's account with `--fingerprint`, once you have compared that account's fingerprint with them by a second channel.

## Problem
Adding a device of another developer's account had no check that the invitation came from the account you meant.

## Use
Run `nxs member add <invitation> --role <role> --fingerprint <fingerprint>`. `nxs` computes the fingerprint from the invitation and adds the device only when the two match; without the flag, or when they differ, it refuses with `forbidden`. A device or agent of an account this device already knows needs no fingerprint.
