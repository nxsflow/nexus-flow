# Merge gate

The merge gate decides, for every pull request, whether pm may merge it or the owner reviews it
first. A sub-agent judges the pull request against each rule your team wrote, and `nxs merge-gate
decide` makes the decision on top of those verdicts the same way every time. A workflow posts the
decision as the status check `merge-gate`, and a ruleset on the base branch requires it, so a pull
request the gate keeps for the owner cannot merge without the owner's approval, whatever an
agent's prompt says.

Every command on this page is run against `nxs` by a test, and the output shown is what `nxs`
printed there; commit ids differ on your device and are written as `[..]`.

## The parts

| Part | What it is |
| --- | --- |
| The rules | `factory/merge-gate/gate.toml`, and the list of rules on what comes back to the owner in `factory/GENESIS.md` |
| `nxs merge-gate rules` | Reads every rule from the base branch and gives each an id |
| The verdict | A sub-agent in pm's session judges the pull request against each rule and writes JSON; pm posts it as a comment on the pull request |
| `nxs merge-gate decide` | Reads the rules, the verdict, the changed paths and the reviews, and decides `pm` or `owner` |
| The status check | The workflow posts the decision as the commit status `merge-gate` on the pull request's head commit |

`nxs` never touches the network for either command: it reads the local git and the files it is
given, and opens no database, so both run in CI. The workflow fetches what the forge knows and
posts what `nxs` decided.

## An empty gate sends everything to the owner

`nxs init` installs the gate's files with the rest of the [factory](nxs-factory). The shipped
`gate.toml` has one rule, and no owner yet:

```console
$ git init -q -b main
$ nxs init --md
...
$ cat factory/merge-gate/gate.toml
# The merge gate's rules and settings (RFC 0010, "The merge rules"). nxs merge-gate reads this file
# from the base branch, never from a pull request's head. Until owners and verdict_authors are
# filled in, the file cannot be read, and the gate sends every pull request to the owner.

format = 1

# What the gate decides when no rule says otherwise: "owner" or "pm".
default = "owner"

# The forge logins whose approving review counts as the owner's.
owners = []

# The forge logins whose comments may carry the verdict.
verdict_authors = []

[[rule]]
id = "decided-design"
effect = "pm"
text = """
The pull request only carries out decisions the owner has already made
and departs from none of them.
"""
```

The gate reads its rules from commits, so commit them first. Until `owners` and `verdict_authors`
are filled in, the rules cannot be read, and the decision is `owner` for every pull request:

```console
$ git add -A
$ git commit -q -m "Start the factory"
$ git rev-parse HEAD
[$start]
$ nxs merge-gate decide --md --base $start --head $start
- decision `owner`, status `pending`: Waits for the owner: rules unreadable
- base `[..]`, head `[..]`
- owner approved the head: no

## Reasons

- `rules_unreadable`: the rules cannot be read: `factory/merge-gate/gate.toml`: `owners_empty`; `factory/merge-gate/gate.toml`: `verdict_authors_empty`
```

## Write the rules

`gate.toml` holds the gate's settings and your team's merge rules:

```toml file=factory/merge-gate/gate.toml
format = 1
default = "owner"
owners = ["dana"]
verdict_authors = ["acme-agent"]

[[rule]]
id = "decided-design"
effect = "pm"
text = """
The pull request only carries out decisions the owner has already made
and departs from none of them.
"""
```

- `format` is `1`. What format 1 decides never changes, so an upgrade of `nxs` cannot change
  which pull requests reach the owner.
- `default` is what the gate decides when no rule says otherwise: `owner` or `pm`.
- `owners` are the forge logins whose approving review counts as the owner's.
- `verdict_authors` are the forge logins whose comments may carry the verdict, here the account
  your agents work under.
- Each `[[rule]]` has an `id` you choose (lowercase letters, digits and hyphens), an `effect` and
  a `text` in Markdown, which the sub-agent judges.

A rule with the effect `owner` sends the pull request to the owner when it falls under the rule,
unless all it does there carries out a decision the owner already made. A rule with the effect
`pm` lets pm merge when the pull request meets it, but never overrides an `owner` rule the pull
request falls under.

Give the gate's files a code owner too: the gate holds only while a change to its rules, to
GENESIS and to the workflow goes to the owner. Then commit both, and read every rule the gate
will judge by:

```text file=CODEOWNERS
/factory/ @dana
/CODEOWNERS @dana
```

```console
$ git add -A
$ git commit -q -m "Fill in the merge gate"
$ nxs merge-gate rules --md
- the rules at `[..]`, which the gate judges every pull request by
- default `owner`
- owners `dana`
- verdict authors `acme-agent`

## `genesis.1`: owner, from `factory/GENESIS.md`

Anything a user sees first: the product's public interface, its names and output, the README, the documentation, default texts, release notes.

## `genesis.2`: owner, from `factory/GENESIS.md`

A change to a stored format, or a migration of stored data.

## `genesis.3`: owner, from `factory/GENESIS.md`

Anything that cannot be undone: a published package or release, a release tag, deleted data, a deleted branch with work on it.

## `genesis.4`: owner, from `factory/GENESIS.md`

Money: a new paid service, or a higher bill from one we use.

## `genesis.5`: owner, from `factory/GENESIS.md`

Any change to this file, to CODEOWNERS, to the merge rules, to the workflows that release, sign or deploy, or to the branch rules on the base branch.

## `decided-design`: pm, from `factory/merge-gate/gate.toml`

The pull request only carries out decisions the owner has already made
and departs from none of them.
```

The rules on what comes back to the owner come first: each item of the list after the mark
`<!-- nexus-flow: owner-rules -->` in `factory/GENESIS.md` is a rule with the effect `owner` and
the id `genesis.<n>`, its position in the list (see [genesis](nxs-genesis)). Then come the rules
of `gate.toml`, in their order.

`nxs merge-gate rules` reads from the branch `[git] base` names in `nexus-flow.toml`, or from the
commit `--base` gives. Without `--md` it prints JSON. When anything cannot be read, it lists each
problem, such as `owners_empty` or `mark_missing`, and exits non-zero, so a team runs it to check
its rules before it asks the owner to review them.

## Decide on a pull request

A pull request changes some code on a branch of its own:

```rust file=prices.rs
/// A price in cents.
pub struct Price(pub i64);
```

```console
$ git checkout -q -b prices
$ git add prices.rs
$ git commit -q -m "Store prices in cents"
$ git rev-parse main
[$base]
$ git rev-parse HEAD
[$head]
```

`nxs merge-gate decide` takes the base commit, the commit the pull request's base branch points
at, and the head commit. Without a verdict, it keeps the pull request for the owner:

```console
$ nxs merge-gate decide --md --base $base --head $head
- decision `owner`, status `pending`: Waits for the owner: verdict invalid
- base `[..]`, head `[..]`
- owner approved the head: no

## Reasons

- `verdict_invalid`: no valid verdict: no verdict was given, or its file could not be read
```

## The verdict

When pm has reviewed a pull request that is ready for review, it gives a sub-agent the rules from
`nxs merge-gate rules --base <base>`, the diff and the prompt in `factory/merge-gate/prompt.md`.
The sub-agent writes one verdict, in the format `factory/merge-gate/verdict.schema.json`
describes:

```json file=verdict.json
{
  "format": 1,
  "base": "$base",
  "head": "$head",
  "verdicts": [
    { "rule": "genesis.1", "outcome": "not_concerned", "reason": "Nothing a user sees changes." },
    { "rule": "genesis.2", "outcome": "not_concerned", "reason": "No stored format changes." },
    { "rule": "genesis.3", "outcome": "not_concerned", "reason": "Nothing is published or deleted." },
    { "rule": "genesis.4", "outcome": "not_concerned", "reason": "No paid service." },
    { "rule": "genesis.5", "outcome": "not_concerned", "reason": "No rule, CODEOWNERS or workflow changes." },
    { "rule": "decided-design", "outcome": "met", "reason": "Only carries out the decision on prices." }
  ]
}
```

It names the base and head it judged, and has exactly one entry per rule, each with an `outcome`
and a `reason` for people:

- For an `owner` rule: `not_concerned` (the pull request does nothing the rule names),
  `decided` (it falls under the rule, but only carries out a decision the owner made, which
  `decision` cites with the `path` of a file at the base commit, such as a decided design, and
  optionally its `section`), `applies` (it needs the owner) or `unsure`.
- For a `pm` rule: `met`, `not_met` or `unsure`.

`--verdict` reads a verdict from a file:

```console
$ nxs merge-gate decide --md --base $base --head $head --verdict verdict.json
- decision `pm`, status `success`: pm may merge: decided-design
- base `[..]`, head `[..]`
- owner approved the head: no

## Reasons

- `pm_rule`: pm rules met: `decided-design`
$ nxs merge-gate decide --base $base --head $head --verdict verdict.json
{"base":"[..]","head":"[..]","decision":"pm","reasons":[{"code":"pm_rule","rules":["decided-design"]}],"owner_approved":false,"status":"success","description":"pm may merge: decided-design"}
```

The JSON has the `decision`, the `reasons` for it, whether the owner approved the head, the
`status` to post (`success` when pm may merge or the owner approved, `pending` otherwise) and the
`description` the status shows. The gate allows the merge; pm still merges only once its own
review passes and every other required check is green.

## The verdict as a comment

pm posts the verdict as a comment on the pull request: a line `<!-- nexus-flow:
merge-gate-verdict -->`, then a fenced `json` block with the verdict. The workflow fetches the
pull request's comments as GitHub lists them, and `--comments` finds the verdict among them: the
newest comment by a login in `verdict_authors` that holds the mark. Comments by anyone else are
ignored. Here the sub-agent found that the pull request changes what users see:

```json file=comments.json
[
  {
    "id": 1,
    "user": { "login": "acme-agent" },
    "created_at": "2026-12-13T10:00:00Z",
    "body": "<!-- nexus-flow: merge-gate-verdict -->\n```json\n{\"format\":1,\"base\":\"$base\",\"head\":\"$head\",\"verdicts\":[{\"rule\":\"genesis.1\",\"outcome\":\"applies\",\"reason\":\"Changes the price shown to users.\"},{\"rule\":\"genesis.2\",\"outcome\":\"not_concerned\",\"reason\":\"No stored format.\"},{\"rule\":\"genesis.3\",\"outcome\":\"not_concerned\",\"reason\":\"Nothing published.\"},{\"rule\":\"genesis.4\",\"outcome\":\"not_concerned\",\"reason\":\"No paid service.\"},{\"rule\":\"genesis.5\",\"outcome\":\"not_concerned\",\"reason\":\"No rule changes.\"},{\"rule\":\"decided-design\",\"outcome\":\"not_met\",\"reason\":\"No decision covers the shown price.\"}]}\n```"
  }
]
```

```console
$ nxs merge-gate decide --md --base $base --head $head --comments comments.json
- decision `owner`, status `pending`: Waits for the owner: genesis.1
- base `[..]`, head `[..]`
- owner approved the head: no

## Reasons

- `applies`: rule `genesis.1`: Changes the price shown to users.
```

If the newest verdict comment is for another base or head, there is no valid verdict, and the
gate does not fall back to an older one: every push needs a new verdict.

## The owner's approval

`--reviews` reads the pull request's reviews as GitHub lists them. The owner has approved when
the latest deciding review of a login in `owners` approves the head commit; an approval of an
earlier commit does not count, and a request for changes keeps the pull request with the owner.
Once the owner approves, the status turns `success`, while the decision stays `owner`:

```json file=reviews.json
[
  {
    "user": { "login": "dana" },
    "state": "APPROVED",
    "commit_id": "$head",
    "submitted_at": "2026-12-13T11:00:00Z"
  }
]
```

```console
$ nxs merge-gate decide --md --base $base --head $head --comments comments.json --reviews reviews.json
- decision `owner`, status `success`: Approved by the owner: genesis.1
- base `[..]`, head `[..]`
- owner approved the head: yes

## Reasons

- `applies`: rule `genesis.1`: Changes the price shown to users.
```

## A pull request cannot loosen its own gate

A pull request that changes the rules is judged by the rules it would replace. This one tries to
let pm merge everything:

```console
$ git checkout -q main
$ git checkout -q -b loosen
```

```toml file=factory/merge-gate/gate.toml
format = 1
default = "pm"
owners = ["dana"]
verdict_authors = ["acme-agent"]
```

```console
$ git commit -q -am "Let pm merge everything"
$ git rev-parse HEAD
[$loose]
```

`nxs merge-gate rules` still reads the base branch, `main`, and the gate decides by those rules,
whatever the head says:

```console
$ nxs merge-gate rules --md
- the rules at `[$base]`, which the gate judges every pull request by
- default `owner`
...
```

Even a verdict that lets every rule pass does not let it through, because the pull request
changes a path CODEOWNERS gives the owner, at the base commit:

```json file=verdict.json
{
  "format": 1,
  "base": "$base",
  "head": "$loose",
  "verdicts": [
    { "rule": "genesis.1", "outcome": "not_concerned", "reason": "Nothing a user sees changes." },
    { "rule": "genesis.2", "outcome": "not_concerned", "reason": "No stored format changes." },
    { "rule": "genesis.3", "outcome": "not_concerned", "reason": "Nothing is published or deleted." },
    { "rule": "genesis.4", "outcome": "not_concerned", "reason": "No paid service." },
    { "rule": "genesis.5", "outcome": "not_concerned", "reason": "Says it changes no rule." },
    { "rule": "decided-design", "outcome": "met", "reason": "Says it carries out a decision." }
  ]
}
```

```console
$ nxs merge-gate decide --md --base $base --head $loose --verdict verdict.json
- decision `owner`, status `pending`: Waits for the owner: CODEOWNERS
- base `[..]`, head `[..]`
- owner approved the head: no

## Reasons

- `codeowners`: CODEOWNERS covers `factory/merge-gate/gate.toml`
```

## How it decides

`nxs merge-gate decide` checks, in this order:

1. The rules cannot be read: `owner`, with the reason `rules_unreadable`.
2. The verdict is not valid: `owner`, with `verdict_invalid` and what is wrong. A valid verdict is
   JSON of format 1 for this base and head, with one entry for every rule and none for an id that
   is not a rule, an outcome its rule's effect allows, a non-empty reason, and a `decision` exactly
   for `decided`, whose file exists at the base commit.
3. Every reason the owner is needed: `codeowners`, with the changed paths a CODEOWNERS rule covers
   at the base commit, the old path of a rename included; `changes_requested`, when an owner's
   latest deciding review requests changes; then `unsure` and `applies`, for each rule in order.
   Any of these, and the decision is `owner`.
4. Otherwise pm may merge when `default` is `pm` (the reason `default`) or a `pm` rule is `met`
   (`pm_rule`). When neither holds, the decision is `owner`, with the reason `default`.

The same commits and the same files give the same output, byte for byte. It exits 0 whenever it
decided, `owner` included, and non-zero only when it cannot decide, such as when `--base` or
`--head` is not a commit: then nothing is posted, and the missing status check blocks the merge.

## The status check

`factory/merge-gate/github-workflow.yml` is the shipped workflow. Copy it into
`.github/workflows/merge-gate.yml`: `nxs` writes nothing outside `factory/`. It runs when a pull
request is opened, pushed to or marked ready for review, when a verdict comment is posted and when
a review is submitted or dismissed, and skips drafts. It checks out the base commit, never the
head's code, runs `nxs merge-gate decide` with the comments and reviews it fetched, and posts
`status` and `description` as the commit status `merge-gate` on the head commit.

On the base branch, a ruleset must require the status check `merge-gate`, from GitHub Actions, so
a status posted with any other token does not count. Then a pull request the gate gives to pm has
`merge-gate` green, and one it keeps for the owner stays pending, and nobody can merge it, pm
included, until the owner approves its head commit.

## What it does not do

- It does not make the verdict right. The verdict per rule is a model's judgement: only the
  decision on top of it is deterministic, and the gate fails safe on every gap it can see, not on
  a confident wrong verdict.
- The verdict rests on a prompt: any session that works under a login in `verdict_authors` can
  post one, the session whose pull request is judged included.
- It checks only that a cited decision's file exists, not that the pull request follows it.
- It does not set up the repository rules. The guarantee holds only while a ruleset requires
  `merge-gate` from GitHub Actions and CODEOWNERS gives `.github/`, `factory/merge-gate/` and
  `factory/GENESIS.md` to the owner.
- A GENESIS rule's id is its position: a rule inserted above it renumbers the rest.
- It speaks GitHub: the reviews, the workflow and the status check are GitHub's.
