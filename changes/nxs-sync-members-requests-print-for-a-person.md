---
type: feature
tickets: [NXS-333]
---
In a terminal, v2's `nxs sync`, member, request, merge-gate and write commands print for a person.

## Problem
In a terminal, these commands printed output written for an agent, not for a person.

## Use
In a terminal, `nxs sync` shows its state as a traffic light with the member's fields and what to do about changes the relay refused; `nxs member list` is a table of role, member, kind, ticket and tag with sessions under their parent; `nxs request list` groups requests into incoming and outgoing, and `nxs request show` reads as a conversation. Every other write (space, session, device, member, goal) prints one `✓` line and its fields, `nxs merge-gate decide` its decision and status in colour with the reasons as a list, and `nxs merge-gate rules` the settings and each rule with its text. Pairing codes and invitations are printed whole; `-v` shows ids and account fields in full. JSON and Markdown do not change.
