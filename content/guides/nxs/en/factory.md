# Factory

The factory is your team's way of working, written down where every agent reads it and the owner
reviews it: how work moves from a ticket to a merge, which roles there are, and the rules the merge
gate judges a pull request by. It lives in files in the repository, in `factory/`, and the files
are the truth: nexus-flow keeps no copy of them anywhere else. `nxs` installs a minimal set that
runs on day one, and from then on the files are your team's.

Every command on this page is run against `nxs` by a test, and the output shown is what `nxs`
printed there.

## The files

`nxs init` installs the factory with the rest of the repository's setup: it runs `nxs factory
install`, whose report is the line before the genesis line.

```console
$ git init -q -b main
$ nxs init --md
...
- `nxs factory install` wrote `factory/CONFIG.md`, `factory/FACTORY.md`, `factory/merge-gate/gate.toml`, `factory/merge-gate/github-workflow.yml`, `factory/merge-gate/prompt.md`, `factory/merge-gate/verdict.schema.json`, `factory/roles/coder.md`, `factory/roles/pm.md`, `factory/status-note.md`; commit them; there is no CODEOWNERS file, so no code owner reviews a change to the factory's files
...
$ ls factory
CONFIG.md
FACTORY.md
GENESIS.md
genesis-guide.md
merge-gate
roles
status-note.md
$ ls factory/roles factory/merge-gate
factory/merge-gate:
gate.toml
github-workflow.yml
prompt.md
verdict.schema.json

factory/roles:
coder.md
pm.md
```

- `FACTORY.md` says how work moves: the life of a ticket, what pm does and never does, and the
  rules for every coding agent.
- `CONFIG.md` holds the values your team fills in: the owner, the tracker, how many lanes run side
  by side, the base branch, the gate command and the merge rule. It is Markdown for agents and
  people; a value a command must read the same way every time goes into `nexus-flow.toml`
  instead, as the base branch does.
- `roles/` holds one file per role. `pm.md` and `coder.md` ship; you add your own, such as a legal
  or a marketing role.
- `merge-gate/` holds the merge gate's rules and settings, the format of its verdict, the prompt
  for the sub-agent that judges a pull request, and the workflow that posts its decision. The
  [merge gate](nxs-merge-gate) page explains them.
- `status-note.md` is the template of the daily note (see [status notes](nxs-status)).

`GENESIS.md` and `genesis-guide.md` sit beside them, but are the [genesis](nxs-genesis)'s, which
`nxs genesis create` writes.

nexus-flow reads nothing inside these files but one block: the `prime` key in a role file's front
matter, which chooses what `nxs prime` prints to a session of that role. Everything else is a
prompt for agents and text for people, and its shape is yours.

## A role is a file

A role exists when its file exists, and its name is the file's name without `.md`: lowercase
letters, digits and hyphens, starting with a letter. A session that joins the space for a role
(`nxs member add <invitation> --role <role>`) is refused when `factory/roles/<role>.md` is not in
the working tree, so no session holds a role nobody wrote down. `owner`, `developer`, `app` and
`migration` are the roles of the space itself and cannot be role files.

Add a role by writing its file:

```markdown file=factory/roles/legal.md
# Role: legal

You review the contracts and the legal texts on your ticket, and nothing else.
```

## Install the defaults again

`nxs factory install` compares each shipped file with the file at the same path, and reports its
state. It opens no database, so it runs in a cloud session or CI without a key store:

```console
$ nxs factory install --md
- `factory/CONFIG.md`: current
- `factory/FACTORY.md`: current
- `factory/merge-gate/gate.toml`: current
- `factory/merge-gate/github-workflow.yml`: current
- `factory/merge-gate/prompt.md`: current
- `factory/merge-gate/verdict.schema.json`: current
- `factory/roles/coder.md`: current
- `factory/roles/pm.md`: current
- `factory/status-note.md`: current

No CODEOWNERS file: no code owner reviews a change to the factory's files.
```

It lists only the files nexus-flow ships: the role `legal` you added is not listed, and nothing
ever writes it. Once you change a shipped file, it is your team's, and no install or update
touches it again:

```markdown file=factory/roles/coder.md
# Role: coding agent

You work on exactly one ticket, test first, and open a draft pull request for it.
```

```console
$ nxs factory install --md
- `factory/CONFIG.md`: current
- `factory/FACTORY.md`: current
- `factory/merge-gate/gate.toml`: current
- `factory/merge-gate/github-workflow.yml`: current
- `factory/merge-gate/prompt.md`: current
- `factory/merge-gate/verdict.schema.json`: current
- `factory/roles/coder.md`: team
- `factory/roles/pm.md`: current
- `factory/status-note.md`: current

No CODEOWNERS file: no code owner reviews a change to the factory's files.
```

Each file has one of these states:

- `written`: it was missing, so the current default was written.
- `current`: it is the current default, so nothing was done.
- `older_default`: it is a default an earlier release shipped, so nothing was done. `nxs factory
  install --update` replaces it with the current default and reports `updated`.
- `team`: it is anything else, so nothing is done, with `--update` or without. A newer default
  never reaches a file you changed: read the release notes and change it yourself.
- `retired`: nexus-flow no longer ships it, and it is still there for you to keep or delete.

`nxs` recognises every version it ever shipped, after turning CRLF line endings into LF, so a
default checked out on Windows still reads as unchanged. It never deletes a file, never writes a
path it does not ship, and never commits: what it writes lands in your working tree and reaches
the base branch through a pull request. An upgrade of `nxs` installs nothing until someone runs
`nxs factory install`.

## Give the factory a code owner

The roles and the merge gate's rules decide what agents may do and when the owner is asked, so a
change to them must go through the owner's review. On GitHub, CODEOWNERS does that. `nxs factory
install` reads the CODEOWNERS file where GitHub looks for it (`.github/CODEOWNERS`, `CODEOWNERS`,
then `docs/CODEOWNERS`) and names every factory file no rule in it covers:

```text file=CODEOWNERS
/factory/roles/ @dana
```

```console
$ nxs factory install --md
- `factory/CONFIG.md`: current
- `factory/FACTORY.md`: current
- `factory/merge-gate/gate.toml`: current
- `factory/merge-gate/github-workflow.yml`: current
- `factory/merge-gate/prompt.md`: current
- `factory/merge-gate/verdict.schema.json`: current
- `factory/roles/coder.md`: team
- `factory/roles/pm.md`: current
- `factory/status-note.md`: current

`CODEOWNERS` gives no code owner to:

- `factory/CONFIG.md`
- `factory/FACTORY.md`
- `factory/merge-gate/gate.toml`
- `factory/merge-gate/github-workflow.yml`
- `factory/merge-gate/prompt.md`
- `factory/merge-gate/verdict.schema.json`
- `factory/status-note.md`
```

It reports, and never writes CODEOWNERS: that file is yours, and a change to it comes back to the
owner. A rule for the whole folder covers every file:

```text file=CODEOWNERS
/factory/ @dana
```

```console
$ nxs factory install
{"files":[{"path":"factory/CONFIG.md","state":"current"},{"path":"factory/FACTORY.md","state":"current"},{"path":"factory/merge-gate/gate.toml","state":"current"},{"path":"factory/merge-gate/github-workflow.yml","state":"current"},{"path":"factory/merge-gate/prompt.md","state":"current"},{"path":"factory/merge-gate/verdict.schema.json","state":"current"},{"path":"factory/roles/coder.md","state":"team"},{"path":"factory/roles/pm.md","state":"current"},{"path":"factory/status-note.md","state":"current"}],"codeowners":{"file":"CODEOWNERS","uncovered":[]}}
```

Without `--md`, the report is JSON: `files`, each with its `path` and `state`, ordered by path,
and `codeowners`, with the `file` it read and the paths it leaves `uncovered`, or `null` when the
repository has no CODEOWNERS file.

## Which copy counts

Two readers use two copies of the factory, and each copy is fixed:

- **A session reads its working tree.** Every agent and `nxs` read the files as they are checked
  out where the session runs, local changes included. A branch can try a changed role before it
  merges.
- **What judges a pull request reads the base branch.** The [merge gate](nxs-merge-gate) reads the
  rules from the commit the base branch points at, never from the pull request's head, so a pull
  request that loosens a rule is judged by the rule it would replace.

## Lanes and sessions

A lane is a session working on a ticket for a role. nexus-flow stores no lanes: which session
holds which role on which ticket is in its member record (`nxs member list`), and whether its
lane is still held follows from its ticket's state and the rule in your CONFIG.md. pm applies
that rule and the limit on lanes itself. When pm starts a session, it writes the agent
framework's handle on it, such as a session id, as a comment on the session's ticket, so that it
and a later pm can message or end that session.

## What it does not do

- It does not stop a session from changing its own rules in its working tree. The guard is at the
  merge: the merge gate reads the base branch, and CODEOWNERS sends the change to the owner. A
  repository without CODEOWNERS has no such guard; `nxs factory install` says so, but cannot make
  one.
- It does not read what a role says. A role file that is empty or wrong is the team's to find;
  `nxs prime` reports only a `prime` block it cannot read.
- It does not count lanes, so a pm that miscounts can open one lane too many.
- It does not bring a newer default to a file you changed, and it recognises only the defaults
  nexus-flow shipped: a file that differs by one character is yours.
