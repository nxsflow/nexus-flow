---
type: feature
tickets: [NXS-693]
facade: breaking
---
A factory edit can name the version its text was written against: when the rule is at another version now, nothing is written and the edit fails with `factory_version_moved` and the version it is at.

## Problem
A page that loaded a rule, let a person edit it and then called `factoryEdit` wrote over whatever stood by then. A change another device made while the person was editing, and that the sync had brought in, was replaced without anyone seeing it.

## Use
In the browser package, pass the part's `version` as `baseVersion`: `engine.factoryEdit(spaceId, "config", markdown, why, { baseVersion: part.version })`. When `config` is at another version, the call rejects with `kind` `factory-version-moved`, `code` `factory_version_moved` and `currentVersion`, the version it is at, or `null` when the part has no text yet. Read the part again and edit that text. Without `baseVersion` the call works as before. On the command line it is `nxs factory edit config --file config.md --why "…" --base <version>`, with the version `nxs factory show` prints.

The check compares with what this database holds, so an edit made on another device goes unseen when it is not synced yet or arrives during the edit. Both edits are then written, as without the check, and the one that lost still shows in the part's history: the newer change has a gap. For embedders of the facade, `FactoryEdit` has a new field `base_version`, which a struct literal must set (`None` keeps today's behaviour), and the factory's proposal error has the new variant `VersionMoved`.
