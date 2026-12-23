---
type: breaking
tickets: [NXS-460]
facade: breaking
---
`nxs member add` gives every session of a role the same ad-hoc space, and `nxs member remove`
keeps the ad-hoc space it empties, so a repository creates its ad-hoc spaces once instead of one
per session.

## Problem
Every role session, and every pm, got an ad-hoc space of its own, which `nxs member remove`
deleted again. manufakt.io's relay lets a person's identity create 50 spaces in all, for good, so
a repository run on agents used up that allowance within weeks.

## Use
pm runs `nxs member add <invitation> --role coder` as before. For the repository's first coder
session it creates the coder space; every later coder session is added to that same space as a
reader, with its role record keyed by its member id, and `nxs prime` reads it from there. The
device's `nxs member add <invitation> --role pm` does the same for pm's own space. `Engine::member_add`
behaves the same way.

## Migration
`nxs member remove` (and `Engine::member_remove`) now leaves an emptied ad-hoc space in place, with
its role records, for the next session of that role. Until the person's device is an admin of
the role spaces pm creates (RFC 0001, "Roles in a space"), pm stays their last admin, so
`nxs session end` run as pm refuses with `conflict` once pm has created a role space. Spaces
created before this change are reused where they hold a record of the role.
