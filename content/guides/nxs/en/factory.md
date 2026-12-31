# Factory

The factory is your team's way of working, written down where every agent reads it and the owner
reviews it: how work moves from a ticket to a merge, which roles there are, and the rules the merge
gate judges a pull request by. It lives in the repository's factory space, a space beside the
repository's own, as one text per part, and every change to a text is recorded there with its
reason. `nxs` installs a minimal set that runs on day one, and from then on the texts are your
team's.

Every command on this page is run against `nxs` by a test, and the output shown is what `nxs`
printed there.

## The parts

`nxs init` installs the factory with the rest of the repository's setup: it runs `nxs factory
install`, whose report is the line that names the factory space.

```console
$ git init -q -b main
$ nxs init --md
...
- `nxs factory install` wrote `config`, `factory`, `merge-gate-prompt`, `merge-gate-rules`, `merge-gate-schema`, `role:coder`, `role:pm`, `status-note` into the factory space, and `.github/workflows/merge-gate.yml`; commit it
...
$ nxs factory list --md
| Part | Version | Changed | By | Open proposal |
| --- | --- | --- | --- | --- |
| factory | [..] | [..] | [..] | – |
| config | [..] | [..] | [..] | – |
| status-note | [..] | [..] | [..] | – |
| merge-gate-rules | [..] | [..] | [..] | – |
| merge-gate-prompt | [..] | [..] | [..] | – |
| merge-gate-schema | [..] | [..] | [..] | – |
| role:coder | [..] | [..] | [..] | – |
| role:pm | [..] | [..] | [..] | – |
```

- `factory` says how work moves: the life of a ticket, what pm does and never does, and the rules
  for every coding agent.
- `config` holds the values your team fills in: the owner, the tracker, how many lanes run side by
  side, the base branch, the gate command and the merge rule. It is Markdown for agents and people;
  a value a command must read the same way every time goes into `nexus-flow.toml` instead, as the
  base branch does.
- `role:<name>` is one part per role. `role:pm` and `role:coder` ship; you add your own, such as a
  legal or a marketing role.
- `merge-gate-rules`, `merge-gate-schema` and `merge-gate-prompt` are the merge gate's rules and
  settings, the format of its verdict, and the prompt for the sub-agent that judges a pull request.
  The [merge gate](nxs-merge-gate) page explains them.
- `status-note` is the template of the daily note (see [status notes](nxs-status)).

The genesis is a part of the factory space too, but `nxs genesis create` writes it (see
[genesis](nxs-genesis)). `nxs factory show <part>` prints one text, and `nxs factory history
<part>` its changes, newest first.

nexus-flow reads nothing inside these texts but one block: the `prime` key in a role's front
matter, which chooses what `nxs prime` prints to a session of that role. Everything else is a
prompt for agents and text for people, and its shape is yours. A text holds no HTML: a change that
holds any is refused with `factory_text_has_html` and the line, before anything is written.

### The files beside it

`nxs init` also writes the same defaults as files into `factory/`, which `nxs prime` and the merge
gate read until they read the space, and the merge gate's workflow into `.github/workflows/`,
since the forge runs only files:

```console
$ ls factory
CONFIG.md
FACTORY.md
GENESIS.md
genesis-guide.md
merge-gate
roles
status-note.md
```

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

`nxs factory install` compares each shipped text with the text of the same part in the factory
space, and reports its state, then the state of the merge gate's workflow. It writes into the
factory space, so it runs on a person's device; an agent's session is refused with
`factory_change_needs_a_person`.

```console
$ nxs factory install --md
- `config`: current
- `factory`: current
- `merge-gate-prompt`: current
- `merge-gate-rules`: current
- `merge-gate-schema`: current
- `role:coder`: current
- `role:pm`: current
- `status-note`: current
- `.github/workflows/merge-gate.yml`: current
```

It lists only the parts nexus-flow ships: a role you added is not listed, and nothing ever writes
it. Once you change a shipped text, it is your team's, and no install or update touches it again:

```markdown file=coder.md
---
prime:
  genesis: pointer
  goals: pointer
  tickets: own
---
# Role: coding agent

You work on exactly one ticket, test first, and open a draft pull request for it.
```

```console
$ nxs factory edit role:coder --file coder.md --why "Our coding agents open draft pull requests." --md
# role:coder · [..]

Changed from version [..].
$ nxs factory install --md
- `config`: current
- `factory`: current
- `merge-gate-prompt`: current
- `merge-gate-rules`: current
- `merge-gate-schema`: current
- `role:coder`: team
- `role:pm`: current
- `status-note`: current
- `.github/workflows/merge-gate.yml`: current
```

Each part has one of these states:

- `written`: it held no text, so the current default was written.
- `current`: it is the current default, so nothing was done.
- `older_default`: it is a default an earlier release shipped, so nothing was done. `nxs factory
  install --update` replaces it with the current default and reports `updated`.
- `team`: it is anything else, so nothing is done, with `--update` or without. A newer default
  never reaches a text you changed: read the release notes and change it yourself.
- `retired`: the role was retired in the factory space, so no default is written over it.

The workflow has the same states, except `retired`. `nxs` recognises every version it ever
shipped, after turning CRLF line endings into LF. Each default it writes is a change of its own in
the part's history, with the source `shipped-default`. It never deletes a part, and never writes a
part it does not ship. An upgrade of `nxs` installs nothing until someone runs `nxs factory
install`.

```console
$ nxs factory install
{"parts":[{"part":"config","state":"current"},{"part":"factory","state":"current"},{"part":"merge-gate-prompt","state":"current"},{"part":"merge-gate-rules","state":"current"},{"part":"merge-gate-schema","state":"current"},{"part":"role:coder","state":"team"},{"part":"role:pm","state":"current"},{"part":"status-note","state":"current"}],"files":[{"path":".github/workflows/merge-gate.yml","state":"current"}]}
```

Without `--md`, the report is JSON: `parts`, each with its `part` and `state`, ordered by part, and
`files`, the workflow with its `path` and `state`.

An edit of a text you read a while ago can name the version it was written against, as `nxs
factory show` prints it: `nxs factory edit role:coder --file coder.md --why "…" --base <version>`
writes only while the part is still at that version, and otherwise fails with
`factory_version_moved`, names the version the part is at, and writes nothing. It compares with
what this device holds: an edit made on another device and not synced yet goes unseen.

## Which copy counts

Two readers use two copies of the factory, and each copy is fixed:

- **A session reads its working tree.** Every agent and `nxs prime` read the files as they are
  checked out where the session runs, local changes included. A branch can try a changed role
  before it merges.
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
  merge: the merge gate reads the base branch, and CODEOWNERS sends the change to the owner.
- It does not read what a role says. A role that is empty or wrong is the team's to find; `nxs
  prime` reports only a `prime` block it cannot read.
- It does not count lanes, so a pm that miscounts can open one lane too many.
- It does not bring a newer default to a text you changed, and it recognises only the defaults
  nexus-flow shipped: a text that differs by one character is yours.
