---
type: feature
tickets: [NXS-643]
facade: none
---
A pm session in a checkout whose `nexus-flow.toml` has no `[space] coordination` line now uses the one coordination space it holds, so it can post to the owner's board without the line.

## Problem
A checkout committed before its coordination existed has no `[space] coordination` line. A pm session there, even one that manufakt.io's page had added to the coordination, was refused at `nxs needs-owner post` and every other command that needs the coordination, with "nexus-flow.toml names no coordination space", until someone added the line by hand.

## Use
- In a session, where `nexus-flow.toml` names no coordination, commands use the coordination space the session's database holds, if it holds exactly one.
- A session that holds two or more is refused with their ids: name the one this repository belongs to with `coordination = "<space id>"` under `[space]` in `nexus-flow.toml`. A session that holds none is refused as before.
- A file that names a coordination is followed as it is, and a device without the line is unchanged: `nxs space join-coordination` writes the line there.
