---
type: feature
tickets: [NXS-526]
facade: breaking
---
The browser package's `tickets()` gives each ticket the fields a board shows: its description, labels, priority, holder, dates, dependencies, dependents and notes, and its design, acceptance criteria and closing comment.

## Problem
A page that loaded `@nexus-flow/browser` got only each ticket's id, key, title, status, resolution and state, so a board could show neither what a ticket is about, who holds it, what it waits for, nor its notes and dates.

## Use
Each ticket of `await engine.tickets(spaceId)` is a `TicketItem` (see the package's `.d.ts`) with `description`, `design`, `completionCriterion`, `closingComment`, `labels`, `priority` (0 to 4), `assignee`, `parent`, `due`, `deferUntil`, `createdAt`, `updatedAt`, `closedAt`, `deps`, `dependents` and `notes`. Every key is there, `null` or empty when unset. `assignee` and each note's `author` are `{ kind, name, role }`, by a member's tag or the text v1 kept, never a member id or an account fingerprint. `deps` and `dependents` are `{ key, kind }`, `kind` being `dependsOn` or `contributesTo`. Each note is `{ author, createdAt, text }`. Library embedders get the same fields through `Engine::tickets` with `TicketQuery { details: true, .. }`; a `TicketQuery` written out field by field without `..TicketQuery::default()` needs the new `details` field.
