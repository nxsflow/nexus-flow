---
type: feature
tickets: [NXS-635]
facade: changed
---
Every repository and coordination space now gets a factory space of its own, the space that will hold its rules (RFC 0013). `nxs init` and `nxs space create-coordination` create it, and a space created earlier gets it on the next sync of an admin device of the person's account.

## Problem
A repository's rules lived only in its `factory/` folder, where a browser could not read them and every writer of the repository could change them. There was no space to move them into.

## Use
Nothing to run: `nxs init`, `nxs space create-coordination` and `nxs sync` create the factory space and record it in the space it belongs to. The owner's devices are its admins; `nxs member add` makes developers, apps and pm its readers, and the new frame role `ci` (`nxs member add --role ci`) a reader of the repository's factory space only. Joining and leaving a coordination is now recorded in the repository space too. The browser package's `spaces()` lists the factory spaces with `kind: "factory"`, and library embedders see them in `Engine::spaces` and `Engine::listed_spaces`. The `nxs factory` commands that read and write the rules come in a later release.
