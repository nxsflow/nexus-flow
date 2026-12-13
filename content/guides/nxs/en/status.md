# Daily status notes

The owner of a repository should not have to read every agent's transcript to know where the work
stands. Once a day, pm writes a **status note** instead: a headline, a few paragraphs, and lines of
five kinds, namely what changed, what works now, what waits for the owner, what was decided without
the owner, and what broke or is blocked. A note lives in the repository's space, beside the
tickets, so every member and every device reads the same notes from its local copy.

`nxs status` has five verbs: `draft` gathers the facts, `write` stores a note, `list` and `show`
read notes, and `waiting` says what waits for the owner now. Ids and keys differ on your device and
are written as `[..]`. Where the page needs one again, the output names it, as `[$question]`, and a
later command or file uses it by that name, as `$question`.

## The template

`nxs init` writes `factory/status-note.md`, the template pm writes each note by: what goes into
the headline, the order of the body, and what never goes into a note. It is your team's from then
on, so change it to the note you want to read.

```console
$ git init -q
$ nxs init --md
...
$ ls factory
CONFIG.md
FACTORY.md
GENESIS.md
genesis-guide.md
merge-gate
roles
status-note.md
```

## Gather the facts

A question to the owner is a ticket of the type `question`; it stays in the owner's queue until it
is closed. Here is one, and a feature whose pull request waits for the owner's review:

```console
$ nxs ticket create --type question --title "Which billing provider?" --description "Two offers are on the table." -q
[$question]
$ nxs ticket create --type feature --title "Sign in with email" --description "Customers sign in without a password." -q
[$feature]
$ nxs ticket work $feature --pr https://github.com/acme/app/pull/12 --md
...
```

`nxs status draft` gathers what a note is written from, from the local copy alone: the period, the
health the rule computes from the goals in focus, and the lines it can gather without judgement.
The period runs from the end of the last note, or 24 hours back; `--date`, `--time-zone`,
`--since` and `--now` set it by hand, as here, so the draft prints the same every time:

```console
$ nxs status draft --date 2026-12-08 --time-zone Europe/Berlin --since 2026-12-07T05:00:00Z --now 2026-12-08T05:00:00Z --md
# - · 2026-12-08 (draft)

2026-12-07T05:00:00Z to 2026-12-08T05:00:00Z (Europe/Berlin)

Health: no_coordination_space

## What waits for the owner

- Which billing provider? ([$question])

Template: factory/status-note.md (exists)
```

The health comes from the goals in focus, and goals live in the coordination space of a group of
repositories (see [requests across repositories](nxs-requests)). This repository belongs to no
group, so the rule computes no health and says why, `no_coordination_space`; `no_goal_in_focus`
and `no_work_for_goals` are the other reasons. Without `--md` the draft is JSON in the shape
`nxs status write` reads, with `headline` and `body` empty.

## Write the note

pm fills in the draft: the headline, the body, the health if it sees what no ticket shows, and the
lines the draft cannot gather, such as the pull request that waits for review. A line points at
one ticket, decision, pull request, request or goal, or at nothing:

```json file=note.json
{
  "date": "2026-12-08",
  "time_zone": "Europe/Berlin",
  "since": "2026-12-07T05:00:00Z",
  "until": "2026-12-08T05:00:00Z",
  "headline": "Payments wait for the choice of a billing provider",
  "body": "No goal is in focus yet, so the note sets no health.",
  "items": [
    { "kind": "works", "text": "Customers can sign in with their email" },
    { "kind": "waits", "text": "Which billing provider?", "target": { "kind": "ticket", "label": "$question" } },
    { "kind": "waits", "text": "The sign-in pull request waits for your review", "target": { "kind": "pr", "url": "https://github.com/acme/app/pull/12" } },
    { "kind": "decided", "text": "Sessions expire after 30 days" }
  ]
}
```

`nxs status write` stores it, from a file or from stdin with `-`, and prints the note as stored. A
note is never edited:

```console
$ nxs status write note.json
{"id":"[$note]"[..]
```

## Read notes

`nxs status show` prints one note in full: the newest by default, or the note of a date, or a note
by its id. `nxs status list` prints the notes newest day first, and with `--index` one line per
note:

```console
$ nxs status show 2026-12-08 --md
# - · 2026-12-08

Health: no_coordination_space

Payments wait for the choice of a billing provider

No goal is in focus yet, so the note sets no health.

## What works now

- Customers can sign in with their email

## What waits for the owner

- Which billing provider? ([$question])
- The sign-in pull request waits for your review (#12)

## What was decided

- Sessions expire after 30 days
$ nxs status list --index --md
2026-12-08 · - · none · Payments wait for the choice of a billing provider · 2 waiting
```

The first part of the heading is the repository's name in its group, and `-` while it has none.
`--since`, `--until` and `--limit` narrow the list, and `--all-spaces` lists the notes of every
space the device holds.

## What waits for the owner

`nxs status waiting` answers the owner's question "what do you need from me?": the lines of the
newest note that still wait, and every ticket of the owner's queue that no such line names.

```console
$ nxs status waiting --md
- Which billing provider? ([$question]) · 2026-12-08
- The sign-in pull request waits for your review (#12) · 2026-12-08
```

A line waits while what it points at is open, read now rather than when the note was written. A
pull request's state is the one a ticket's work link records for its URL, so a line on a pull
request that no ticket records never waits. Once the owner has answered and the question is
closed, its line no longer waits, and `show` marks it answered:

```console
$ nxs ticket work $question --artifact https://docs.example.com/billing-provider --md
...
$ nxs ticket close $question --reason "Stripe, as the owner decided." --md
...
$ nxs status waiting --md
- The sign-in pull request waits for your review (#12) · 2026-12-08
$ nxs status show --md
...
## What waits for the owner

- Which billing provider? ([$question]) (answered)
- The sign-in pull request waits for your review (#12)
...
```

## Correct a note

A note is never edited, and never deleted by `nxs`. To correct one, write a new note of the same
day that names it in `corrects`, by the id `write` printed:

```json file=correction.json
{
  "date": "2026-12-08",
  "time_zone": "Europe/Berlin",
  "since": "2026-12-07T05:00:00Z",
  "until": "2026-12-08T05:00:00Z",
  "headline": "Payments use Stripe",
  "body": "The owner chose Stripe the same morning.",
  "items": [
    { "kind": "decided", "text": "Sessions expire after 30 days" }
  ],
  "corrects": "$note"
}
```

```console
$ nxs status write correction.json --md
# - · 2026-12-08

Health: no_coordination_space

Payments use Stripe

The owner chose Stripe the same morning.

## What was decided

- Sessions expire after 30 days
```

From then on the correction is the note of the day; `--all` lists the corrected note too:

```console
$ nxs status list --index --md
2026-12-08 · - · none · Payments use Stripe · 0 waiting
$ nxs status list --all --index --md
2026-12-08 · - · none · [..] · [..] waiting
2026-12-08 · - · none · [..] · [..] waiting
```

A second note of a day that corrects nothing is kept beside the first, and `write` warns on
stderr. `nxs status show 2026-12-08` then refuses with `ambiguous_note` and lists both ids, so you
name the one you mean.

## A line of a kind this version does not know

A later version of `nxs` may add a kind of line. This version reads such a line as written, with
its position, text and target, but cannot know the kind's name, so its JSON carries
`"kind": null` and `"open": null`:

```json
{ "kind": null, "position": 1, "text": "Shipped 0.7", "target": null, "open": null }
```

`show` and `list` print such lines after the five kinds this version knows; in Markdown they come
last, under a heading of their own:

```markdown
## Of a kind this version does not know

- Shipped 0.7
- Shipped the relay (#7)
```

Such a line never waits for the owner, so `nxs status waiting` and `list --index` never count it,
and `nxs status write` refuses a kind it does not know with `validation`. Once NoCentralDB keeps
the name of an option it does not know, the kind prints as written.
