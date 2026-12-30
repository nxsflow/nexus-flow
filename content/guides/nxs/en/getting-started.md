# Getting Started

nexus-flow is one binary, `nxs`. You install it on your own device, give a repository its space,
and from then on every agent session in that repository starts with `nxs prime`.
This page walks through those steps. Every command on it is run against `nxs` by a test, and the
output shown is what `nxs` printed there; ids and versions differ on your device and are written
as `[..]`.

## Install

v2 is in beta, so install from the beta channel. The script puts `nxs` into `~/.local/bin`
without sudo, and verifies the download before it installs it:

```sh
curl -fsSL https://nxsflow.com/nxs/install.sh | NXF_CHANNEL=beta sh
```

Check that your shell finds it:

```console
$ nxs --version
nxs [..]
```

`nxs self-update` later updates it to the newest verified release on its channel.

## Give a repository its space

When your repository syncs through manufakt.io, `nxs sync` at its root gives it its space: once
your device is in your account, it joins your account's space of the repository's `origin`
remote, or creates the space there when your account holds none, and writes `nexus-flow.toml`.
`nxs init` gives the repository its space on this device alone, without the network, for island
mode or before you sign in. This page uses `nxs init`, since its commands run without a browser.

Run `nxs init` at the root of a git repository. It works the same in a new repository and in one
you already have:

```console
$ git init -q
$ nxs init --md
- created the repository space `[..]` and recorded it in `nexus-flow.toml`; commit the file
- no relay is set, so the space stays on this device in island mode; `nxs sync --relay <url>` connects it
- the account's identity is `[..]`; a relay's allowlist admits the account by it
- added the line asking for `nxs prime` to `AGENTS.md`; commit it
- created `CLAUDE.md` with `@AGENTS.md`, so Claude Code reads `AGENTS.md`; commit it
- this device is the space's only admin: if it is lost, nobody can add or remove members again; add a second admin device
- `nxs factory install` wrote `config`, `factory`, `merge-gate-prompt`, `merge-gate-rules`, `merge-gate-schema`, `role:coder`, `role:pm`, `status-note` into the factory space, and `.github/workflows/merge-gate.yml`; commit it
- `nxs factory install` wrote `factory/CONFIG.md`, `factory/FACTORY.md`, `factory/merge-gate/gate.toml`, `factory/merge-gate/github-workflow.yml`, `factory/merge-gate/prompt.md`, `factory/merge-gate/verdict.schema.json`, `factory/roles/coder.md`, `factory/roles/pm.md`, `factory/status-note.md`; commit them; there is no CODEOWNERS file, so no code owner reviews a change to the factory's files
- `nxs genesis create` wrote `factory/GENESIS.md`, `factory/genesis-guide.md`; fill in GENESIS and commit them; there is no CODEOWNERS file, so no rule sends a change of `factory/GENESIS.md` to the owner
```

`nxs` prints JSON by default, because agents read it; `--md` prints Markdown, in a terminal too.
Run `nxs init` again and it changes nothing: it names the space the file already holds.

`nxs init` runs on your own device, never in a container such as a cloud session: the device
keeps its keys in the system's key store, and a container has none. A session joins the space
through the device instead.

## What lands in the repository

```console
$ ls -A
.git
.github
AGENTS.md
CLAUDE.md
factory
nexus-flow.toml
```

`nexus-flow.toml` names the repository's space and the base branch. It holds no secret, since a
space id grants nothing, so it is committed:

```console
$ cat nexus-flow.toml
# nexus-flow.toml, committed. Holds no secret: a space id grants nothing.
format = 1

[space]
repository = "[..]"

[git]
base = "main"
```

`AGENTS.md` gets one line, which asks every session to run `nxs prime`. If there was an
`AGENTS.md` already, the line is added to it. `CLAUDE.md` points Claude Code at `AGENTS.md`.

```console
$ cat AGENTS.md
Run `nxs prime` at the start of every session and after every context compaction, and read its whole output.
```

The way of working is installed into the repository's factory space, a space beside the
repository's own: how work moves (`factory`), the repository's values (`config`), the pm and coder
roles, the merge gate's rules, its prompt and the format of its verdict, and the daily status
note. `nxs factory show <part>` prints one of them, and a change to them goes through `nxs factory
propose` (see [factory](nxs-factory)). `.github/workflows/merge-gate.yml` is the one file the
install writes, since the forge runs only files: the workflow that posts the [merge
gate](nxs-merge-gate)'s decision.

`factory/` holds the same defaults as files, which `nxs prime` reads until it reads the factory
space, and the product description, `GENESIS.md`, with a guide for filling it in. They are the
defaults; they belong to your team from now on, and an update of `nxs` never overwrites what you
changed.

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

Commit all of it:

```console
$ git add -A
$ git commit -q -m "Set up nexus-flow"
```

## What lands on the device

Tickets, decisions, goals and status notes are not files in the repository: they live in a
database on the device, outside every working tree. On Linux it is under
`~/.local/share/nexus-flow`, on macOS under `~/Library/Application Support/nexus-flow`, and on
Windows under `%LOCALAPPDATA%\nexus-flow`. `NXS_DATA_DIR` moves it on every platform.

```console
$ ls -A ~/.local/share/nexus-flow
device
$ ls -A ~/.local/share/nexus-flow/device
nocentraldb.sqlite
nocentraldb.sqlite-files.lock
```

The device's keys are not in that folder: they are in the system's key store, the keychain on
macOS and the Secret Service on Linux.

## Sign in

Until it has a relay, the space stays on this device. `nxs sign-in` signs the device in to
manufakt.io, whose relay syncs the space to your other devices and to your agents' sessions. It
signs in to the stage your build of nxs offers, staging.manufakt.io on an alpha or a beta and
manufakt.io on a stable release, and opens manufakt.io's connect page in the system browser;
once you have confirmed there, it prints:

```console
$ nxs sign-in --md
- signed in to manufakt.io's staging stage
- the account this device holds becomes your manufakt.io account at the first sync
```

The next `nxs sync` sends the space to the relay. `nxs sign-out` signs the device out again; its
account and database stay as they are.

## Start every session with nxs prime

`nxs prime` prints what a session reads before it starts: how to use `nxs`, and the decisions in
force. The line in `AGENTS.md` makes every agent run it, at the start and after every context
compaction. In a new space there are no decisions yet:

```console
$ nxs prime --md
# Using nxs

## nxs

    nxs sync                               # send your writes and fetch the others'; no read touches the network
    nxs sync --status                      # what is not confirmed yet, and when you last synced
    nxs prime                              # this text again, after a compaction
...
# Decisions in force
```

`nxs <command> --help` lists every command's flags.
