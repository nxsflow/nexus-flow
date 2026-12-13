# Genesis

`factory/GENESIS.md` describes your product: what you build and for whom, its principles in
priority order, what it must never do, what it trades for what, its limits, and what has to come
back to you before it merges. Every agent reads it before it starts a ticket, and where a ticket
disagrees with it, the file wins. `nxs` writes it once from a template, and from then on it is
your team's: no command, update or migration of nexus-flow ever writes over it.

Every command on this page is run against `nxs` by a test, and the output shown is what `nxs`
printed there; commit ids and times differ on your device and are written as `[..]`.

## Create it

`nxs init` creates the GENESIS with the rest of the factory: it runs `nxs genesis create`, whose
report is the last line it prints.

```console
$ git init -q -b main
$ nxs init --md
...
- `nxs genesis create` wrote `factory/GENESIS.md`, `factory/genesis-guide.md`; fill in GENESIS and commit them; there is no CODEOWNERS file, so no rule sends a change of `factory/GENESIS.md` to the owner
```

It writes two files: `factory/GENESIS.md`, the template for you to fill in, and
`factory/genesis-guide.md`, the guide that explains each section and how to write it. Both are
in the binary, so creating them needs no network. In a repository that has its space already,
`nxs genesis create` creates them on its own.

## The template

The template has the sections a GENESIS needs, each with a line in italics or a text in square
brackets for you to replace:

```console
$ cat factory/GENESIS.md
# GENESIS.md — [product]

> Fill this file in with `factory/genesis-guide.md` beside you. Replace every text in square brackets and every italic line with your own words, then delete this note.
...
## What has to come back through me

pm decides everything else. The following come to me first, asked for in a ticket:

<!-- nexus-flow: owner-rules -->
- Anything a user sees first: the product's public interface, its names and output, the README, the documentation, default texts, release notes.
- A change to a stored format, or a migration of stored data.
- Anything that cannot be undone: a published package or release, a release tag, deleted data, a deleted branch with work on it.
- Money: a new paid service, or a higher bill from one we use.
- Any change to this file, to CODEOWNERS, to the merge rules, to the workflows that release, sign or deploy, or to the branch rules on the base branch.
```

How you structure the rest of the file is up to you. nexus-flow reads one thing in it: the rules
on what comes back to you.

## The rules on what comes back to you

The list directly after the line `<!-- nexus-flow: owner-rules -->` holds those rules: each
top-level item is one rule, and items nested under it belong to it. The merge gate checks every
pull request against each of them. The mark finds the list whatever you call its section, in any
language, and it does not show when the Markdown is rendered.

Keep the list right below the mark, with only blank lines between them. A GENESIS without the
mark, with the mark twice, or with something other than a list after it has no rules that can be
read, and then every pull request comes back to you until the mark is restored.

## Run it again

`nxs genesis create` never writes over a GENESIS, so it is safe to run at any time:

```console
$ nxs genesis create --md
- `factory/GENESIS.md`: team: it is there, so nothing was written
- `factory/genesis-guide.md`: current: the current guide, so nothing was done
- CODEOWNERS: there is no CODEOWNERS file, so no rule sends a change of `factory/GENESIS.md` to the owner
```

For `factory/GENESIS.md` it reports one of three states:

- `written`: there was none, so it wrote the template.
- `team`: there is one, with any content, the unchanged template included, so it wrote nothing.
  A file whose name differs only in case, such as `factory/genesis.md`, counts as yours too.
- `tracked`: the file is missing from the working tree but tracked in git, in the index, in
  `HEAD` or on the base branch. It writes nothing and exits with an error that says to restore
  the file from git, since the template would replace your text in the next commit.

The guide is nexus-flow's text, so a newer `nxs` can bring a newer one. `--update` replaces the
guide when it is an earlier version nexus-flow shipped, and reports `updated`; a guide you changed
is reported `team` and left alone. `--update` never touches `factory/GENESIS.md`.

## Who reviews a change

GENESIS changes only through a pull request, like code, and nothing in nexus-flow commits it. The
owner's review comes from your forge's code owners: put `factory/GENESIS.md` under CODEOWNERS with
the owner as its code owner, for example in `.github/CODEOWNERS`:

```text
/factory/GENESIS.md @your-name
```

`nxs genesis create` reads CODEOWNERS where GitHub looks for it and reports whether a rule covers
`factory/GENESIS.md`. It never writes the file: CODEOWNERS is your team's too.

## How agents read it

An agent reads `factory/GENESIS.md` from its working tree, with its own file tools, as it reads
code. A branch can therefore draft a change to GENESIS and work under it before it merges. `nxs`
has no command that prints the file, but `nxs prime` can: the `prime` block at the top of a role
file says whether the session gets it in full or a line that names it:

```yaml
---
prime:
  genesis: full
---
```

`genesis: pointer` prints the line instead of the file, and without the key `nxs prime` prints
neither.

## GENESIS in the repository space

nexus-flow also keeps the GENESIS in the repository's space, for readers without a checkout, such
as manufakt.io. `nxs genesis copy` writes the base branch's `factory/GENESIS.md` into the space,
never the working tree's. Once the template is committed:

```console
$ git add -A
$ git commit -q -m "Set up nexus-flow"
$ nxs genesis copy --md
- factory/GENESIS.md in the space: written, from `[..]` (Set up nexus-flow)
```

The first copy writes the whole file; every later one writes only the blocks a commit changed,
and nothing when the space already holds the base branch's GENESIS:

```console
$ nxs genesis copy --md
- factory/GENESIS.md in the space: current, from `[..]` (Set up nexus-flow)
```

It works the other way too: an edit made to GENESIS in the space is written into the working
tree's file, which the report says, and reaches the base branch only through your pull request.
A block changed both in the working tree and in the space is left as the working tree has it.

The base branch is the one `nexus-flow.toml` names, as your last `git fetch` brought it; the
local branch counts only when no remote has one. Besides `written` and `current`, the report can
say `behind` (your base branch is older than what the space holds, so nothing is copied either
way), `missing` (no base branch, or no GENESIS on it), `unsupported` (Markdown the space cannot
hold, such as an image), and `not_writer`. Only one member copies from git into the space: the
repository's pm, or the owner's devices when there is no pm. Everyone else gets `not_writer` and
still receives the edits made in the space.

`nxs sync` runs the same step after it has fetched the others' writes, and prints its report under
`genesis`. The JSON names every field:

```console
$ nxs genesis copy
{"space":"current","file":"current","path":"factory/GENESIS.md","genesis":{"commit":"[..]","committed_at":"[..]","subject":"Set up nexus-flow","base":"main","copied_at":"[..]","author":"[..]"}}
```
