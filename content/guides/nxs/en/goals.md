# Goals

A goal is what the team pursues now, such as "Sell in Germany". The goals in focus have an order
the owner sets, and the work that serves goal 1 goes before goal 2's, so every agent of the group
takes on what matters most. Goals change neither what a ticket is nor whether it is ready: they
order the ready work. This page adds goals, puts them in order, links tickets to them, and marks
one reached.

Every command on it is run against `nxs` by a test, and the output shown is what `nxs` printed
there. Times and object ids differ on your device and are written as `[..]`.

## Goals live in the coordination space

Several repositories often serve one goal, so goals do not live in a repository's space but in
its coordination space, which the repositories of a group share. A repository that belongs to no
group creates a coordination space of its own, for a group of one; when other repositories join
later, the goals are already where they belong. Without one, `nxs goal add` refuses and names the
command that creates it:

```console
$ git init -q -b main
$ nxs init --md
...
$ nxs space create-coordination --name shop --md
- created the coordination space `[..]` and recorded it in `nexus-flow.toml`; commit the file
- this repository is `shop` in it, its space `[..]`
- this device is the space's only admin: if it is lost, nobody can add or remove members again; add a second admin device
```

`--name` is the repository's short name in the group. Without it, `nxs` takes the last part of
the git remote `origin`.

## Add a goal

A goal has a title, and optionally a description and `--reached-when`, a check a person can make
to say the goal is reached. A goal you add is `later` unless you put it into focus with
`--focus`, where it goes last:

```console
$ nxs goal add --title "Sell in Germany" --reached-when "Ten orders from Germany in one week" --focus --md
# ka.1 · Sell in Germany

- Status: focus, position 1
- Reached when: Ten orders from Germany in one week
- Status set: [..]
- Status set by: [..]
- Created: [..]
- Created by: [..]
- Id: [..]
$ nxs goal add --title "Cut the checkout to one page" --focus --md
...
- Status: focus, position 2
...
$ nxs goal add --title "Offer gift cards" --md
...
- Status: later
...
```

A goal's key has the form of a ticket's: the member's tag, a dot and a number. Keys are counted
per space, so the goal `ka.1` and the ticket `ka.1` are two different things; each command reads
keys in its own space.

## The order of the goals in focus

`nxs goal list` lists the goals in focus in their order, then the proposed and the later ones:

```console
$ nxs goal list --md
| position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- |
| 1 | ka.1 | Sell in Germany | focus | [..] | 0 |
| 2 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
|  | ka.3 | Offer gift cards | later | [..] | 0 |
```

`nxs goal edit` moves a goal in focus with `--first`, `--last`, `--before <goal>` or
`--after <goal>`, and `nxs goal status <goal> focus` brings one into focus, last or where
`--before` or `--after` puts it:

```console
$ nxs goal edit ka.2 --first --md
...
- Status: focus, position 1
...
$ nxs goal status ka.3 focus --after ka.2 --md
...
- Status: focus, position 2
...
$ nxs goal list --md
| position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- |
| 1 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
| 2 | ka.3 | Offer gift cards | focus | [..] | 0 |
| 3 | ka.1 | Sell in Germany | focus | [..] | 0 |
```

A move changes only the goal that moves, so two people who reorder at the same time do not undo
each other's move. `nxs goal edit` changes a goal's title, description, `--reached-when` and
owner, too.

Only a person changes a goal's status or its place in the order: what is in focus decides what
every agent takes on next, so it is the owner's lever. A goal an agent adds is `proposed`, and
`nxs` refuses an agent that tries to put a goal into focus or move it. This device is a person's,
so it may.

## Tickets that serve a goal

A ticket names the goal it serves with `nxs ticket ref --serves`. `nxs` writes the goal's key and
title beside the reference, for a reader that cannot see the coordination space:

```console
$ nxs ticket create --type feature --title "Show prices in euros" --description "Customers in Germany see prices in dollars." -q
ka.1
$ nxs ticket create --type chore --title "Load the exchange rate daily" --description "Prices in euros need the day's rate." -q
ka.2
$ nxs ticket create --type feature --title "Print the order as a PDF" --description "Customers ask for an invoice to keep." -q
ka.3
$ nxs ticket update ka.1 --add-dep ka.2 --md
...
$ nxs ticket ref ka.1 --serves ka.1 --md
# ka.1 · feature · Show prices in euros

- Status: open
- Depends on: ka.2 (open)
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Customers in Germany see prices in dollars.

## References

- serves ka.1 Sell in Germany (ok, focus)
```

`nxs goal show` puts a goal together with this repository's tickets that serve it, and
`nxs ticket list --goal` lists them:

```console
$ nxs goal show ka.1 --md
# ka.1 · Sell in Germany

- Status: focus, position 3
- Reached when: Ten orders from Germany in one week
...

## Tickets

- ka.1 · Show prices in euros · open

## Requests

None.
$ nxs ticket list --goal ka.1 --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.1 | feature | open | - | Show prices in euros |
```

A ticket is in a goal's focus when it serves the goal directly, and also when its epic is, or
when it is a dependency of a ticket that is: `ka.2` serves no goal, but `ka.1` waits for it, so
its work serves the goal too. `nxs ticket list --focus` lists the tickets in focus, in the order
of their goals:

```console
$ nxs ticket list --focus --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.1 | feature | open | - | Show prices in euros |
| ka.2 | chore | open | - | Load the exchange rate daily |
```

`nxs ticket next` orders the ready work by the same rule: the claimed tickets first, then goal 1's
ready tickets, goal 2's and so on, then the tickets that serve no goal in focus, each group by
priority. `ka.1` is blocked, so `ka.2`, which stands in its way, comes before `ka.3`, which
serves no goal:

```console
$ nxs ticket next --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.2 | chore | open | - | Load the exchange rate daily |
| ka.3 | feature | open | - | Print the order as a PDF |
```

`nxs ticket ref` with `--remove` takes a reference away again.

## Reach or drop a goal

A goal is never deleted. One that is reached is `reached`, one the team no longer pursues is
`dropped`, and `--comment` says why. Tickets that served it keep their references:

```console
$ nxs goal status ka.1 reached --comment "Twelve orders in the first week of December." --md
# ka.1 · Sell in Germany

- Status: reached
- Reached when: Ten orders from Germany in one week
- Status set: [..]
- Status set by: [..]
- Status comment: Twelve orders in the first week of December.
...
```

`nxs goal list` leaves reached and dropped goals out; `--all` adds them, and `--status` lists
only the goals of one status:

```console
$ nxs goal list --all --md
| position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- |
| 1 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
| 2 | ka.3 | Offer gift cards | focus | [..] | 0 |
|  | ka.1 | Sell in Germany | reached | [..] | 1 |
```

The `tickets` column counts this repository's tickets that serve the goal. Without `--md`,
`nxs goal list` prints the same as JSON, with each goal's `position`, `status_by` and the other
fields.
