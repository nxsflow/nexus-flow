# Requests across repositories

A product often spans several repositories: an app, the infrastructure it runs on, a component
library. When the app's pm needs work from the infrastructure, it does not open a ticket there: it
cannot write that repository's space, and should not. It sends a **request**. The repositories of a
group share one **coordination space**, which holds their requests; each repository keeps its
tickets in its own space. A request is addressed to a repository, never to a person, so it outlives
the pm who reads it.

This page runs both sides on one device, in two checkouts: `~/project`, the app, and `~/infra`, the
infrastructure. A command acts for the repository whose checkout it runs in. On your devices it is
the same: whoever runs `nxs` in a checkout acts for that repository. Ids, keys and times differ on
your device and are written as `[..]`. Where the page needs one again, the output names it, as
`[$space]`, and a later command uses it by that name, as `$space`.

## Make the group

Give both repositories their space, as [getting started](nxs-getting-started) shows:

```console
$ git init -q
$ nxs init --md
...
$ git init -q ../infra
$ cd ../infra
$ nxs init --md
...
```

In one checkout of the group, create the coordination space. `--name` is the repository's name in
the group; by default it is the last segment of the git remote `origin`:

```console
$ nxs space create-coordination --name central-infra --md
- created the coordination space `[$space]` and recorded it in `nexus-flow.toml`; commit the file
- this repository is `central-infra` in it, its space `[..]`
- this device is the space's only admin: if it is lost, nobody can add or remove members again; add a second admin device
```

The id is recorded beside the repository's own space:

```console
$ cat nexus-flow.toml
# nexus-flow.toml, committed. Holds no secret: a space id grants nothing.
format = 1

[space]
repository = "[..]"
coordination = "[$space]"

[git]
base = "main"
```

Every other repository joins with that id, from its own checkout:

```console
$ cd ../project
$ nxs space join-coordination $space --name app --md
- joined the coordination space `[$space]` and recorded it in `nexus-flow.toml`; commit the file if it changed
- this repository is `app` in it, its space `[..]`
$ nxs repository list --md
| name | space | left |
| --- | --- | --- |
| app | `[..]` | false |
| central-infra | `[..]` | false |
```

A repository belongs to one group at most: `nxs space create-coordination` refuses in a checkout
whose `nexus-flow.toml` already names one. `nxs space leave-coordination` takes a repository out
again; its record stays, so the requests to and from it stay readable.

## Ask for work

The app asks the infrastructure for an endpoint. `--to` takes the repository's name as
`nxs repository list` shows it; `--body-file` reads a longer body from a file, and `--goal` names
the goal the request serves:

```console
$ nxs request create --to central-infra --title "A webhook endpoint for the billing provider" --body "The billing provider posts payment events." --md
# [$request] · A webhook endpoint for the billing provider

- Status: open
- From: app
- To: central-infra
- Direction: outgoing
- Opened: [..] by [..]
- Status set: [..]
- Comments: 0
- Id: [..]

The billing provider posts payment events.

## Thread

None.

## Tickets

None.
```

The request's key, in its first line, is minted the way a ticket's is. A request key is read in the
coordination space and a ticket key in the repository's space, so the two never mix up.

The app's own ticket cannot start before the endpoint exists. Link it to the request, and it
**waits** for it: it stays blocked until the request is done.

```console
$ nxs ticket create --type feature --title "Take payments" --description "Customers pay in the app." -q
[$waiting]
$ nxs request link $request $waiting --md
...
$ nxs ticket blocked --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| [$waiting] | feature | open | - | Take payments |
```

The ticket's JSON says why: its `request` names the request with `"relation": "waits"` and its
status, and its `flags` hold `waits_for_request`.

## Take a request on

On the other side, the infrastructure's pm lists what is addressed to it. `nxs request list` shows
the repository's open and accepted requests, incoming and outgoing, those that serve a goal in
focus first, then the oldest first; `--incoming`, `--outgoing`, `--status` and `--all` narrow or
widen it:

```console
$ cd ../infra
$ nxs request list --incoming --md
| key | title | direction | status | from | to | goal | opened |
| --- | --- | --- | --- | --- | --- | --- | --- |
| [$request] | A webhook endpoint for the billing provider | incoming | open | app | central-infra |  | [..] |
```

Every request has a thread, which both sides and every other member of the coordination space can
write to. A thread entry is never changed:

```console
$ nxs request comment $request --body "Which events must it accept?" --md
# [$request] · A webhook endpoint for the billing provider
...
## Thread

- [..] · [..] · comment

  Which events must it accept?

## Tickets

None.
```

Then the receiving side accepts the request, or declines it with a reason. Every change of status
writes an entry into the thread, with the comment or the reason:

```console
$ nxs request accept $request --comment "We take it." --md
# [$request] · A webhook endpoint for the billing provider

- Status: accepted
...
- [..] · [..] · status: accepted

  We take it.

## Tickets

None.
```

The work itself is tickets in the infrastructure's own space. Link each one to the request, and it
**serves** it:

```console
$ nxs ticket create --type feature --title "Billing webhook endpoint" --description "For the app's request." -q
[$serving]
$ nxs request link $request $serving --md
...
```

When the work is delivered, the receiving side marks the request done. It decides when that is;
`nxs request show` lists its tickets for the request, with their "done" and "on main" states, so the
decision is made with them in view:

```console
$ nxs request done $request --md
# [$request] · A webhook endpoint for the billing provider

- Status: done
...
- [..] · [..] · status: done

## Tickets

- `[..]` · Billing webhook endpoint · serves · done: false · on main: false
```

## The waiting ticket is ready

Back in the app, the ticket that waited is no longer blocked:

```console
$ cd ../project
$ nxs ticket ready --md
| key | type | status | priority | title |
| --- | --- | --- | --- | --- |
| [$waiting] | feature | open | - | Take payments |
```

## Reopen, decline, unlink

A request moves by one rule, and `nxs` refuses a move outside it with
`request_transition_not_allowed`:

| From | To | Who | With |
| --- | --- | --- | --- |
| (new) | open | the asking side | `nxs request create` |
| open | accepted | the receiving side | `nxs request accept` |
| open or accepted | declined | the receiving side | `nxs request decline --reason <text>` |
| accepted | done | the receiving side | `nxs request done` |
| declined or done | open | the asking side | `nxs request reopen --reason <text>` |

The app finds the endpoint drops refunds and reopens the request; the reason goes into the thread,
and its waiting ticket is blocked again:

```console
$ nxs request reopen $request --reason "It drops refunds." --md
# [$request] · A webhook endpoint for the billing provider

- Status: open
...
- [..] · [..] · status: open

  It drops refunds.

## Tickets

- `[..]` · Take payments · waits · done: false · on main: false
```

This time the infrastructure declines, with a reason, and clears its ticket's link:

```console
$ cd ../infra
$ nxs request decline $request --reason "Refunds go through support." --md
# [$request] · A webhook endpoint for the billing provider

- Status: declined
...
- [..] · [..] · status: declined

  Refunds go through support.

## Tickets

- `[..]` · Billing webhook endpoint · serves · done: false · on main: false
$ nxs request unlink $serving --md
...
```

A declined request still blocks the ticket that waits for it. The app's pm unlinks that ticket with
`nxs request unlink` once it does the work another way, or reopens the request.

`nxs request list --all` shows every request of the group, not only this repository's:

```console
$ nxs request list --all --status declined --md
| key | title | direction | status | from | to | goal | opened |
| --- | --- | --- | --- | --- | --- | --- | --- |
| [$request] | A webhook endpoint for the billing provider | incoming | declined | app | central-infra |  | [..] |
```

## Learning of a request

Every read answers from the device's local copy; no read touches the network. A request reaches
the other repository once its copy has synced it, so `nxs request list` and `show` say what the
local copy holds, not what the other side has decided since.

To hear of a request without asking again and again, a pm runs `nxs request watch` in the
background. It keeps the database open and syncing, prints one JSON line per open or accepted
request (`"change": "snapshot"`), then one line per change to the repository's requests and their
threads as it arrives. With `--once` it exits after the first change another member made, so an
agent framework that wakes a session when a background command ends wakes the pm through it.

Role sessions, such as a coder's, write no request: every `nxs request` command refuses them with
`forbidden`. They see the request their ticket waits for through a copy pm keeps for them.
