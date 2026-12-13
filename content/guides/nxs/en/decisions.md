# Decisions

A decision is a rule your team made, written down with why it was made and the option it was
chosen over. `nxs prime` prints every decision in force at the start of every session, so an agent
starts its work knowing the rules. Decisions live in the repository's space, beside its tickets,
not as files in the repository. No decision is ever edited or deleted: a rule that changes is a
new decision that supersedes the old one, and the old one stays readable.

Every command on this page is run against `nxs` by a test, and the output shown is what `nxs`
printed there; ids differ on your device and are written as `[..]`.

## A repository to work in

The examples run in a new repository whose branch is `main`, the base branch `nexus-flow.toml`
names, because whether a decision is on main is read from that branch:

```console
$ git init -q -b main
$ nxs init --md
...
```

## Record a decision

`nxs decision add` writes a decision in one step. It prints the decision in full, JSON by default
and Markdown with `--md`:

```console
$ nxs decision add --md --title "Prices are stored in cents, as integers" --why "floats round, and a sum of prices must be exact" --instead-of "floats; decimal strings" --topic money --topic storage --ticket NXS-12 --decided-by Dana --date 2026-12-01 --slug prices-in-cents
# 2026-12-01 · NXS-12 · Prices are stored in cents, as integers

- Decided by: Dana
- Why: floats round, and a sum of prices must be exact
- Instead of: floats; decimal strings
- Topics: money, storage
```

- `--title` states the rule itself, in one line of at most 200 characters: `nxs prime` prints
  every title in force to every session, so the title has to say the rule, not announce it.
- `--why` and `--instead-of` are required, and so is at least one `--topic`, a lowercase tag.
- `--ticket` names what the decision is about: a ticket key such as `ka.42`, a range such as
  `ka.13..ka.23`, or the id of a ticket in another tracker, such as `NXS-12`, which is kept as
  written. Give it more than once for several tickets; the first one is the decision's triggering
  ticket. Without it, the decision has `no ticket`.
- `--decided-by` says who decided. In an agent session it defaults to the session's role, such
  as `pm` or `coder on ka.42`. On your own device there is no role to default to, so `nxs` refuses
  the decision until you name who decided: a record must never guess it.
- `--date` is the day it was decided, today's in UTC when left out, so a decision made in a
  meeting last week carries that day.
- `--body` or `--body-file` adds Markdown below the fields, for the reasons that do not fit on one
  line.

The decision's handle is how you name it from then on: `YYYY-MM-DD-<ticket>-<slug>`, here
`2026-12-01-NXS-12-prices-in-cents`. The slug is the title's words, cut at 60 characters, unless
`--slug` gives one; a decision without a ticket has `no-ticket` in its handle.

## Read decisions

`nxs decision list` prints the index: one line per decision, oldest first, each ending with its
handle:

```console
$ nxs decision list --md
2026-12-01 · NXS-12 · Prices are stored in cents, as integers · 2026-12-01-NXS-12-prices-in-cents
```

`nxs decision show` prints one decision in full, by its handle or its object id:

```console
$ nxs decision show 2026-12-01-NXS-12-prices-in-cents --md
# 2026-12-01 · NXS-12 · Prices are stored in cents, as integers

- Decided by: Dana
- Why: floats round, and a sum of prices must be exact
- Instead of: floats; decimal strings
- Topics: money, storage
```

Two decisions written at the same time with the same date, ticket and title share a handle. `nxs`
warns when you write one, `show` refuses the shared handle and lists the object ids, and the
index lines of both end with their object id instead, which `show` takes.

## Supersede a decision

A rule that changes gets a new decision that names the old one with `--supersedes`. `--pr` links
the pull request whose code the decision describes:

```console
$ nxs decision add --md --title "Prices are stored in the minor unit of their currency" --why "the yen has no cents" --instead-of "cents for every currency" --topic money --ticket NXS-20 --supersedes 2026-12-01-NXS-12-prices-in-cents --pr https://github.com/acme/shop/pull/7 --decided-by Dana --date 2026-12-05 --slug minor-units
# 2026-12-05 · NXS-20 · Prices are stored in the minor unit of their currency

- Decided by: Dana
- Why: the yen has no cents
- Instead of: cents for every currency
- Topics: money
- Supersedes: 2026-12-01-NXS-12-prices-in-cents

> Not yet on main (https://github.com/acme/shop/pull/7)
```

The old decision is no longer in force as soon as the new one is written, also while the new one
is not on main yet. The index says both:

```console
$ nxs decision list --md
2026-12-01 · NXS-12 · Prices are stored in cents, as integers · superseded by 2026-12-05-NXS-20-minor-units · 2026-12-01-NXS-12-prices-in-cents
2026-12-05 · NXS-20 · Prices are stored in the minor unit of their currency · not yet on main · 2026-12-05-NXS-20-minor-units
```

`--current` leaves out every decision that is superseded, which leaves the rules in force:

```console
$ nxs decision list --md --current
2026-12-05 · NXS-20 · Prices are stored in the minor unit of their currency · not yet on main · 2026-12-05-NXS-20-minor-units
```

The old decision stays as it was written, and says what replaced it:

```console
$ nxs decision show 2026-12-01-NXS-12-prices-in-cents --md
# 2026-12-01 · NXS-12 · Prices are stored in cents, as integers

- Decided by: Dana
- Why: floats round, and a sum of prices must be exact
- Instead of: floats; decimal strings
- Topics: money, storage

> Superseded by 2026-12-05-NXS-20-minor-units
```

A decision can supersede several decisions: give `--supersedes` once for each. It cannot
supersede itself or a decision dated after it.

## When a decision is on main

A decision without `--pr` has no code to wait for, so it is on main once it is made. A decision
with `--pr` is on main once the base branch holds the pull request's commit: one whose title ends
with `(#7)`, as a squash merge on GitHub writes it, or starts with `Merge pull request #7`. Where
there is no such commit, the decision is on main once its triggering ticket is. Here the pull
request is merged:

```console
$ git commit -q --allow-empty -m "Store prices in the minor unit of their currency (#7)"
$ nxs decision list --md --current
2026-12-05 · NXS-20 · Prices are stored in the minor unit of their currency · 2026-12-05-NXS-20-minor-units
```

`nxs` reads this from the local git and never fetches, so it is as fresh as your last
`git fetch`.

## Withdraw a decision

A rule that no longer holds, with nothing in its place, is withdrawn the same way: by a decision
that supersedes it and says so in its title.

```console
$ nxs decision add --md --title "Search results are cached for 60 seconds" --why "the search index is slow under load" --instead-of "no cache" --topic search --decided-by Dana --date 2026-12-06 --slug search-cache
# 2026-12-06 · no ticket · Search results are cached for 60 seconds

- Decided by: Dana
- Why: the search index is slow under load
- Instead of: no cache
- Topics: search
$ nxs decision add --md --title "Search results are not cached: the 60-second cache is withdrawn" --why "the new index answers in time, and a cached result can be stale" --instead-of "a shorter cache" --topic search --supersedes 2026-12-06-no-ticket-search-cache --decided-by Dana --date 2026-12-08 --slug no-search-cache
# 2026-12-08 · no ticket · Search results are not cached: the 60-second cache is withdrawn

- Decided by: Dana
- Why: the new index answers in time, and a cached result can be stale
- Instead of: a shorter cache
- Topics: search
- Supersedes: 2026-12-06-no-ticket-search-cache
```

## Filter the log

The filters combine, with each other and with `--full`, which prints every decision it selects in
full instead of its index line:

- `--topic <tag>`: only the decisions with this topic.
- `--ticket <label>`: only the decisions about this ticket.
- `--since <YYYY-MM-DD>`: only the decisions made on or after this day.
- `--current`: only the decisions in force.

```console
$ nxs decision list --md --topic search
2026-12-06 · no ticket · Search results are cached for 60 seconds · superseded by 2026-12-08-no-ticket-no-search-cache · 2026-12-06-no-ticket-search-cache
2026-12-08 · no ticket · Search results are not cached: the 60-second cache is withdrawn · 2026-12-08-no-ticket-no-search-cache
$ nxs decision list --md --ticket NXS-12
2026-12-01 · NXS-12 · Prices are stored in cents, as integers · superseded by 2026-12-05-NXS-20-minor-units · 2026-12-01-NXS-12-prices-in-cents
$ nxs decision list --md --current --since 2026-12-02
2026-12-05 · NXS-20 · Prices are stored in the minor unit of their currency · 2026-12-05-NXS-20-minor-units
2026-12-08 · no ticket · Search results are not cached: the 60-second cache is withdrawn · 2026-12-08-no-ticket-no-search-cache
```

Read the index first, and the full text of the few decisions your work touches: a whole log in
full costs a session tens of thousands of tokens.

## The rules in force, at every start

`nxs prime` ends with the decisions in force, as index lines:

```console
$ nxs prime --md
# Using nxs
...
# Decisions in force

2026-12-05 · NXS-20 · Prices are stored in the minor unit of their currency · 2026-12-05-NXS-20-minor-units
2026-12-08 · no ticket · Search results are not cached: the 60-second cache is withdrawn · 2026-12-08-no-ticket-no-search-cache
```

A role file can narrow this to the topics the role works on, with `topics` in its `prime` block.
A decision with the topic `all` is printed to every role, whatever topics its role file names, so
give `all` to a rule everyone must see.

## Never edited, never deleted

`nxs` has no command that changes or deletes a decision, and nothing that writes through
nexus-flow can: a decision is corrected by a new one that supersedes it. That holds for every
`nxs` and every app built on nexus-flow, but not against someone who writes to the space with
NoCentralDB's own tools.

Because nothing can be taken out of a decision again, never write secrets or personal data into
one. Referring to a person by their name or identity, as `--decided-by` does, is fine.

## Decisions from files

A repository that kept its decisions as Markdown files in `factory/decisions/`, one file per
decision, moves them into its space with `nxs migrate`. Each file becomes one decision: its name
without `.md` becomes the handle, its heading the date, tickets and title, its fields the fields,
and each `Supersedes:` line a supersession. The files are read from the base branch, and a second
run moves only the files merged since. After the move, `nxs decision` reads them, and
`nxs decision show` prints each one as its file read.
