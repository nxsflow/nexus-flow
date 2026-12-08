# Two coding lanes, and no hourly pm tick

- Date: 2026-12-08
- Ticket: no ticket
- Decided by: the owner, in pm's session ("Lass uns bitte auf 2 lanes reduzieren. Wir verbrennen das Wochen Limit zu schnell"; "Ich glaube den stündlichen Tick brauchen wir gar nicht mehr, weil du über meine Klicks in der Warteschlange von dem Koordinator informiert wirst")

## Decision

At most two coding agents work in parallel.

pm has no hourly tick. pm runs a tick in two cases: when the coordinator relays one of the owner's actions on a card or a ticket, and when a coding session reports. The daily note task stays.

## Why

Four lanes and an hourly tick used up the weekly usage limit too fast. The coordinator already relays every action the owner takes, so a tick on a clock finds nothing new.

## Not taken

- Four lanes.
- A tick every few hours.
