# Tickets

A ticket is one piece of work: what it is for, what has to be true when it is done, what it waits
for, who holds it and which PR carries it. Tickets live in the repository's space, in the database
on your device, so every read is local and every agent session reads the same tickets. This page
creates a few tickets, links them, works one of them through to main, and shows the commands that
read them.

Every command on it is run against `nxs` by a test, and the output shown is what `nxs` printed
there. Times and object ids differ on your device and are written as `[..]`.

## A space to work in

Tickets need the repository's space, so the page starts with one:

```console
$ git init -q -b main
$ nxs init --md
...
```

[Getting started](nxs-getting-started) explains what `nxs init` writes.

## Create a ticket

A ticket has a type (`epic`, `feature`, `bug`, `chore`, `decision` or `question`), a one-line
title and a description that says why it exists. `--dod` gives the acceptance criteria,
`--priority` a priority from `P0` to `P4`, and `--label` a label, as often as you like:

```console
$ nxs ticket create --type feature --title "Show prices in euros" --description "Customers in Germany see prices in dollars and ask what they will pay." --dod "Every price in the shop is shown in euros." --priority P1 --label shop --md
# ka.1 · feature · Show prices in euros

- Status: open
- Priority: P1
- Labels: shop
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Customers in Germany see prices in dollars and ask what they will pay.

## Completion criterion

Every price in the shop is shown in euros.
```

`ka.1` is the ticket's key, the id people, branches and commits use. It is the tag of the member
that created the ticket, a dot, and a number that counts up per tag. `nxs init` gave this device
its tag; yours has another one, such as `p7`, and your first ticket is `p7.1`. The key is set
once, when the ticket is created, and never changes. The ticket also has an object id, the `Id`
line, and every command takes either.

`-q` prints the new key alone, which is handy in a script:

```console
$ nxs ticket create --type chore --title "Load the exchange rate daily" --description "Prices in euros need the day's rate." --label shop -q
ka.2
```

## Link tickets

A relation is changed with a flag of `nxs ticket update`. `ka.1` cannot be done before the rate
loads, so it depends on `ka.2`:

```console
$ nxs ticket update ka.1 --add-dep ka.2 --md
# ka.1 · feature · Show prices in euros

- Status: open
- Priority: P1
- Depends on: ka.2 (open)
- Labels: shop
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Customers in Germany see prices in dollars and ask what they will pay.

## Completion criterion

Every price in the shop is shown in euros.
```

The other relations work the same way, each with an `--add-` and a `--remove-` flag:

- `--add-dep` and `--remove-dep`: a ticket that blocks this one.
- `--add-contributes` and `--remove-contributes`: a ticket this one contributes to, without
  blocking it.
- `--add-mention` and `--remove-mention`: a ticket this one is related to.

An epic groups tickets. A ticket names its epic as its parent, with `--parent` when you create it
or `--set parent=<key>` later:

```console
$ nxs ticket create --type epic --title "Euro prices" --description "Everything a customer in Germany needs to pay in euros." -q
ka.3
$ nxs ticket update ka.1 --set parent=ka.3 --md
# ka.1 · feature · Show prices in euros

- Status: open
- Priority: P1
- Parent: ka.3
- Depends on: ka.2 (open)
- Labels: shop
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Customers in Germany see prices in dollars and ask what they will pay.

## Completion criterion

Every price in the shop is shown in euros.
```

`--set <field>=<value>` changes any field, such as `title`, `priority` or `due`; an empty value
clears an optional one. Several flags in one `update` are one change.

## Labels

Labels are the team's own words for its tickets, such as `shop` or `rfc`. `--add-label` and
`--remove-label` change them, and `--label` narrows a list to the tickets that carry one:

```console
$ nxs ticket update ka.2 --add-label backend --md
# ka.2 · chore · Load the exchange rate daily

- Status: open
- Labels: backend, shop
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Prices in euros need the day's rate.
$ nxs ticket list --label backend --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.2 | chore | open | - | Load the exchange rate daily |
```

## List tickets

`nxs ticket list` lists every ticket in key order:

```console
$ nxs ticket list --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.1 | feature | open | P1 | Show prices in euros |
| ka.2 | chore | open | - | Load the exchange rate daily |
| ka.3 | epic | open | - | Euro prices |
```

It narrows by `--status`, `--type`, `--label`, `--assignee` and `--in <epic>`, which lists an
epic's children:

```console
$ nxs ticket list --in ka.3 --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.1 | feature | open | P1 | Show prices in euros |
```

Whether a ticket can start is not a status: `nxs` derives it from the dependencies. A ticket is
ready when it is open and nothing unresolved blocks it, and blocked when a dependency is still
open. `nxs ticket ready` and `nxs ticket blocked` list them:

```console
$ nxs ticket ready --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.3 | epic | open | - | Euro prices |
| ka.2 | chore | open | - | Load the exchange rate daily |
$ nxs ticket blocked --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.1 | feature | open | P1 | Show prices in euros |
```

`nxs ticket next` lists the work to take up now: the claimed tickets first, then the ready ones, in
the order of priority, type, due date and key, as `nxs ticket ready` orders them. `deferred`,
`closed`, `archived` and `recap` are the other lanes, and `nxs ticket search <text>` finds a text
in titles, descriptions, acceptance criteria and notes.

## Show a ticket

`nxs ticket show` prints one ticket with its relations, notes and work links. Without `--md` it
prints JSON, as every command does, with the derived state beside the stored fields: among others
whether it is ready, blocked or done, and `on_main`, whether its work is on the base branch.

```console
$ nxs ticket show ka.3 --md
# ka.3 · epic · Euro prices

- Status: open
- Children: ka.1
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Everything a customer in Germany needs to pay in euros.
```

## Work on a ticket

`nxs ticket claim` takes a ticket: it is `in_progress` from then on, held by the member that ran
the command. `nxs ticket branch` prints the branch name for it, the key and a slug of the title:

```console
$ nxs ticket claim ka.2 --md
# ka.2 · chore · Load the exchange rate daily

- Status: in_progress
- Assignee: member [..] (owner)
- Labels: backend, shop
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Prices in euros need the day's rate.
$ nxs ticket branch ka.2 --md
ka.2-load-the-exchange-rate-daily
```

A note records what happened on the way. A note is never changed once written:

```console
$ nxs ticket note ka.2 "The rate comes from the central bank's daily feed." --md
### [..]

- Id: [..]

The rate comes from the central bank's daily feed.
```

`nxs ticket work` links the work to the ticket: a PR, a branch, or for a role that works outside
the repository an artifact, such as a published text. `nxs` reads no network, so it learns a PR's
state from whoever records it: the coder when it opens the PR, pm when it merges it.

```console
$ nxs ticket work ka.2 --pr https://github.com/acme/shop/pull/7 --branch ka.2-load-the-exchange-rate-daily --md
...
## Work

- pr https://github.com/acme/shop/pull/7 (open, branch ka.2-load-the-exchange-rate-daily)
...
$ nxs ticket work ka.2 --pr https://github.com/acme/shop/pull/7 --state merged --md
...
## Work

- pr https://github.com/acme/shop/pull/7 (merged, branch ka.2-load-the-exchange-rate-daily)
...
```

## Close a ticket

`nxs ticket close` takes a reason, which the ticket keeps as its closing comment. A ticket closes
as `done` by default, and only with a work link: `nxs` refuses to close a ticket as done that has
none.

```console
$ nxs ticket close ka.2 --reason "The rate loads every morning." --md
# ka.2 · chore · Load the exchange rate daily

- Status: closed
- Resolution: done
- Assignee: member [..] (owner)
- Labels: backend, shop
- Closed: [..]
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

Prices in euros need the day's rate.

## Closing comment

The rate loads every morning.

## Work

- pr https://github.com/acme/shop/pull/7 (merged, branch ka.2-load-the-exchange-rate-daily)

## Notes

### [..]

- Id: [..]

The rate comes from the central bank's daily feed.
```

Done is not yet on main. While agents work side by side, a ticket can be closed before its code
reaches the base branch, and the ticket that depends on it still waits:

```console
$ nxs ticket blocked --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.1 | feature | open | P1 | Show prices in euros |
```

`nxs` finds a ticket on main when a commit on the base branch names its key in its title, as a
squash merge of the PR does. Once that commit is on the local base branch, `ka.1` is ready:

```console
$ git commit -q --allow-empty -m "ka.2: Load the exchange rate daily (#7)"
$ nxs ticket ready --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| ka.1 | feature | open | P1 | Show prices in euros |
| ka.3 | epic | open | - | Euro prices |
```

The base branch is the one `nexus-flow.toml` names, and "on main" is as fresh as your last
`git fetch` of it.

Two other resolutions need no work link. `--as canceled` closes a ticket nobody will do, and
`--as replaced --replaced-by <key>` one whose work goes on in another ticket, such as a duplicate:

```console
$ nxs ticket create --type bug --title "Prices round to the wrong cent" --description "A price of 9.995 shows as 9.99." -q
ka.4
$ nxs ticket close ka.4 --as replaced --replaced-by ka.1 --reason "Rounding is part of showing prices in euros." --md
# ka.4 · bug · Prices round to the wrong cent

- Status: closed
- Resolution: replaced
- Replaced by: ka.1
- Closed: [..]
- Created: [..]
- Updated: [..]
- Id: [..]

## Description

A price of 9.995 shows as 9.99.

## Closing comment

Rounding is part of showing prices in euros.
```

`nxs ticket reopen <key> --reason <text>` opens a closed ticket again, with the reason as a note;
its work links stay. `nxs ticket archive` hides closed tickets from the lists, each with its whole
subtree and only when all of it is closed, and `nxs ticket unarchive` brings them back.

A ticket can also serve a goal, which orders the ready work by what the team pursues; that is
the page on [goals](nxs-goals).
