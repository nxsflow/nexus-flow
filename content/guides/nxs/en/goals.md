# Goals

A goal is what the team pursues now, such as "Sell in Germany". The goals in focus have an order
the owner sets, and the work that serves goal 1 goes before goal 2's, so every agent takes on what
matters most. Goals change neither what a ticket is nor whether it is ready: they order the ready
work. This page adds goals, puts them in order, links tickets to them, marks one reached, and adds
a goal of a group of repositories.

Every command on it is run against `nxs` by a test, and the output shown is what `nxs` printed
there. Times and object ids differ on your device and are written as `[..]`.

## Where goals live

A goal this repository settles alone lives in its repository space, beside its tickets. A goal
that several repositories serve lives in the coordination space their group shares, and names the
repository it serves; the last section adds one. A repository needs no group
for its own goals:

```console
$ git init -q -b main
$ nxs init --md
...
```

## Add a goal

A goal has a title, and optionally a description and `--reached-when`, a check a person can make
to say the goal is reached. A goal you add is `later` unless you put it into focus with
`--focus`, where it goes last:

```console
$ nxs goal add --title "Sell in Germany" --reached-when "Ten orders from Germany in one week" --focus --md
# ka.1 · Sell in Germany

- Status: focus, position 1
- Space: repository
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

A goal's key has the form of a ticket's: the member's tag, a dot and a number. In the repository
space goals and tickets share one count, so the next ticket here is `ka.4`.

## The order of the goals in focus

`nxs goal list` lists the goals in focus in their order, then the proposed and the later ones:

```console
$ nxs goal list --md
| space | position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- | --- |
| repository | 1 | ka.1 | Sell in Germany | focus | [..] | 0 |
| repository | 2 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
| repository |  | ka.3 | Offer gift cards | later | [..] | 0 |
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
| space | position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- | --- |
| repository | 1 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
| repository | 2 | ka.3 | Offer gift cards | focus | [..] | 0 |
| repository | 3 | ka.1 | Sell in Germany | focus | [..] | 0 |
```

A move changes only the goal that moves, so two people who reorder at the same time do not undo
each other's move. `nxs goal edit` changes a goal's title, description, `--reached-when` and
owner, too.

Only a person changes a goal's status or its place in the order: what is in focus decides what
every agent takes on next, so it is the owner's lever. A goal an agent adds is `proposed`, and
`nxs` refuses an agent that tries to put a goal into focus, move it, or change the text of a goal
that is no longer proposed. This device is a person's, so it may.

## Tickets that serve a goal

A ticket names the goal it serves with `nxs ticket ref --serves`. `nxs` writes the goal's key and
title beside the reference, for a reader that cannot see the goal's space:

```console
$ nxs ticket create --type feature --title "Show prices in euros" --description "Customers in Germany see prices in dollars." -q
ka.4
$ nxs ticket create --type chore --title "Load the exchange rate daily" --description "Prices in euros need the day's rate." -q
ka.5
$ nxs ticket create --type feature --title "Print the order as a PDF" --description "Customers ask for an invoice to keep." -q
ka.6
$ nxs ticket update ka.4 --add-dep ka.5 --md
...
$ nxs ticket ref ka.4 --serves ka.1 --md
# ka.4 · feature · Show prices in euros

- Status: open
- Depends on: ka.5 (open)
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
- Space: repository
- Reached when: Ten orders from Germany in one week
...

## Tickets

- ka.4 · Show prices in euros · open

## Requests

None.
$ nxs ticket list --goal ka.1 --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.4 | feature | open | - | Show prices in euros |
```

A ticket is in a goal's focus when it serves the goal directly, and also when its epic is, or
when it is a dependency of a ticket that is: `ka.5` serves no goal, but `ka.4` waits for it, so
its work serves the goal too. `nxs ticket list --focus` lists the tickets in focus, in the order
of their goals:

```console
$ nxs ticket list --focus --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.4 | feature | open | - | Show prices in euros |
| ka.5 | chore | open | - | Load the exchange rate daily |
```

`nxs ticket next` orders the ready work by the same rule: the claimed tickets first, then goal 1's
ready tickets, goal 2's and so on, then the tickets that serve no goal in focus, each group by
priority. `ka.4` is blocked, so `ka.5`, which stands in its way, comes before `ka.6`, which
serves no goal:

```console
$ nxs ticket next --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.5 | chore | open | - | Load the exchange rate daily |
| ka.6 | feature | open | - | Print the order as a PDF |
```

`nxs ticket ref` with `--remove` takes a reference away again.

## Reach or drop a goal

A goal is never deleted. One that is reached is `reached`, one the team no longer pursues is
`dropped`, and `--comment` says why. Tickets that served it keep their references:

```console
$ nxs goal status ka.1 reached --comment "Twelve orders in the first week of December." --md
# ka.1 · Sell in Germany

- Status: reached
- Space: repository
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
| space | position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- | --- |
| repository | 1 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
| repository | 2 | ka.3 | Offer gift cards | focus | [..] | 0 |
| repository |  | ka.1 | Sell in Germany | reached | [..] | 1 |
```

The `tickets` column counts this repository's tickets that serve the goal. Without `--md`,
`nxs goal list` prints the same as JSON, with each goal's `space`, `consumer`, `position`,
`status_by` and the other fields.

## Goals of the group

Several repositories often serve one goal. Such a goal lives in the coordination space, which the
repositories of a group share, so that each of them sees it and ranks its work by it. A repository
that belongs to no group creates a coordination space of its own, for a group of one; when other
repositories join later, the group's goals are already where they belong:

```console
$ nxs space create-coordination --name shop --md
- created the coordination space `[..]` and recorded it in `nexus-flow.toml`; commit the file
- this repository is `shop` in it, its space `[..]`
- this device is the space's only admin: if it is lost, nobody can add or remove members again; add a second admin device
```

`--name` is the repository's short name in the group. Without it, `nxs` takes the last part of
the git remote `origin`.

`nxs goal add --coordination` adds a goal to the coordination space. `--consumer` names the
repository the goal serves, by its name in the group, as `nxs repository list` shows it; a goal of
the group needs one:

```console
$ nxs goal add --coordination --consumer shop --title "One sign-in for every shop" --focus --md
# ka.1 · One sign-in for every shop

- Status: focus, position 1
- Space: coordination
- Consumer: shop
...
$ nxs goal list --md
| space | position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- | --- |
| repository | 1 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
| repository | 2 | ka.3 | Offer gift cards | focus | [..] | 0 |
| coordination | 1 | ka.1 | One sign-in for every shop | focus | [..] | 0 |
```

`nxs goal list` lists the repository's goals first, then the group's, each in its own order, and
`nxs ticket next` ranks the work by the repository's goals in focus, then the group's.
`--coordination` lists the group's alone.

Keys are counted per space, so the group's first goal is `ka.1` too. A key that names a goal in
each space is ambiguous: `nxs goal show ka.1` refuses and names both goals. `--coordination` names
the group's goal, and an object id names exactly one:

```console
$ nxs goal show ka.1 --coordination --md
# ka.1 · One sign-in for every shop
...
```

A request to another repository of the group can serve a goal of the group, never one of a
repository's own.

## Move a goal to the group

A goal that starts in one repository sometimes turns out to need others. `nxs goal move` moves it
to the coordination space: it adds the goal there with the same title, description, "reached
when", status and rank, serving the repository `--consumer` names, and sets the repository's goal
`moved`. A goal in focus arrives in focus among the group's goals, placed by its rank, and a person
may move it in the order afterwards:

```console
$ nxs goal move ka.3 --consumer shop --md
# ka.2 · Offer gift cards

- Status: focus, position 1
- Space: coordination
- Consumer: shop
- Moved from: shop ka.3
...
$ nxs goal list --md
| space | position | key | title | status | status since | tickets |
| --- | --- | --- | --- | --- | --- | --- |
| repository | 1 | ka.2 | Cut the checkout to one page | focus | [..] | 0 |
| coordination | 1 | ka.2 | Offer gift cards | focus | [..] | 0 |
| coordination | 2 | ka.1 | One sign-in for every shop | focus | [..] | 0 |
```


The tickets that served the repository's goal now serve the group's, without being changed: `nxs
goal show` lists them under the group's goal, and `nxs ticket next` ranks them by it. `nxs goal list
--all` shows the moved goal too, with `moved` as its status. A goal moves one way only: a goal of
the group never moves back into a repository, and stays in the group even when one repository
turns out to be enough.

`--contributor <repository>`, on `nxs goal move` or `nxs goal add --coordination`, names a
repository that likely contributes to a goal of the group; repeat it for several. `nxs goal
contributor add` adds one later, and none is removed. It names the goal in the coordination space
first, so `ka.1` is the group's goal here:

```console
$ nxs goal contributor add ka.1 shop --md
# ka.1 · One sign-in for every shop

- Status: focus, position 2
- Space: coordination
- Consumer: shop
- Contributors: shop
...
```
