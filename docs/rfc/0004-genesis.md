# RFC 0004: Genesis storage

Status: Decided (2026-11-20)

This RFC designs where the `genesis` module keeps a team's product description, its GENESIS, and how nexus-flow installs the template and the guide it ships beside it. It follows `factory/GENESIS.md`, "What we build" (the `genesis` row: the product, what we build, for whom, principles, no-gos, trade-offs and what goes back to the owner, stored in git, shipped with a template, a guide and `nxs genesis create`) and the no-go "Never overwrite a team's own GENESIS … on install or upgrade". It says where a GENESIS lives and which copy is the truth, how a change to it reaches the owner, how an agent reads it, how the rules on what comes back to the owner are kept so the merge gate can find them, how `nxs genesis create` installs the template and the guide without ever writing over a team's own text, and how a copy of the base branch's GENESIS reaches the repository space, so manufakt.io can show it. Now that it is decided, a coding ticket can build `nxs genesis create`, the copy and their library counterparts.

## What it solves

A team that lets agents work for days needs its product written down where every agent reads it and the owner reviews every change (GENESIS.md, "What we build"). Today each repository that runs a factory keeps such a file by hand: this one in `factory/GENESIS.md`, nocentraldb in its own `factory/`. v1 has no genesis module; v2 makes it one, which is mostly its template and guide and starts with a single command (decision of 2026-11-15, NEX-33, "genesis is a template and a guide, with a small module that starts with nxs genesis create").

The owner and the agents need from the genesis storage:

- **One file, at one path, in every repository**, so that every role's instructions can point at it and every agent finds it without asking.
- **A change only through the owner's review.** GENESIS says what to build and what comes back to the owner, so an agent must not be able to change it on its own (principle 1).
- **Reads that never wait for the network** (principle 3).
- **Rules on what comes back to the owner that a script can find**, so the merge gate checks every one of them and can tell when one is missing (GENESIS.md, "The merge gate": "The rules in a team's GENESIS on what comes back to the owner are checked the same way").
- **A template that never overwrites a team's own text**, on install and on every upgrade of nexus-flow.
- **A GENESIS that manufakt.io can show** beside the repository's tickets and decisions, read like them from the repository space, with no checkout and no GitHub, and saying which commit it shows.

The owner decided the main choice before this RFC was written, and the text below carries it: a team's GENESIS stays a file in git, and the file is the truth; `nxs` reads it from the working tree (NEX-14; decision of 2026-11-15, "A team's GENESIS and factory files stay in git, and the files are the truth"). The owner decided the two choices this RFC left open on 2026-11-20: the rules on what comes back to the owner are the list after a marker comment (NEX-70), and `nxs genesis create` installs the guide as a shipped default under RFC 0006's rules (NEX-71). On 2026-12-10 the owner decided that nexus-flow writes a copy of the GENESIS into the repository space, so manufakt.io can show it, and that the file in git stays the truth (NXS-426), the mirror NEX-14 had foreseen for when manufakt.io needs to read it.

Out of scope, each elsewhere: the text of the template and the guide, which are default templates the owner decides in their own ticket (GENESIS.md, "What has to come back through me"); the merge gate's rules, their JSON schema and the script that decides, and how that script reads the rules this RFC keeps (RFC 0010, the merge gate, NEX-72); the factory's files, `nxs factory install` and the rules for shipped defaults, which this RFC applies to the guide (RFC 0006); the frame of spaces, members and `nexus-flow.toml` (RFC 0001); and how manufakt.io lays out the view that shows the copy, which is manufakt.io's own. A copy in the coordination space, for a group's view across repositories, is not designed here: manufakt.io is a member of every repository space of the group (RFC 0001, "Roles in a space"), so it reads each repository's copy where it is.

This RFC builds on RFC 0001 ("Creating and finding a space", for the repository's root and `nexus-flow.toml`) and on RFC 0006 ("Which copy is the truth", "Installing the shipped defaults"), and cites NoCentralDB's RFCs as "NoCentralDB RFC", by number and section.

## The design

### Where a GENESIS lives

A repository's GENESIS is one Markdown file at a fixed path, relative to the repository's root, the folder that holds `nexus-flow.toml` (RFC 0001, "Creating and finding a space"):

```
factory/
  GENESIS.md          # the team's product description; written once by `nxs genesis create`, the team's own from then on
  genesis-guide.md    # the guide for filling it in, as nexus-flow ships it; written and updated by `nxs genesis create`
```

**The path is fixed,** next to the factory's files, because every role file and every session's instructions point at it, and the repositories nexus-flow follows already keep it there (this one and nocentraldb). The `factory/` folder is RFC 0006's; GENESIS.md and the guide are neighbours in it, owned by this module, and `nxs factory install` neither writes nor reads them (RFC 0006, "The factory's files").

*Not taken:* `GENESIS.md` at the repository's root (it would sit apart from the files the owner reviews with it, and a root `GENESIS.md` is easy to mistake for a project's README); a setting in `nexus-flow.toml` that names another path (a setting earns its place only when a real team needs it, GENESIS.md, "Every default belongs to the team", and one can be added later without breaking anyone); and several files, one per section (one file is what agents and the owner read in one go, and how a GENESIS is structured inside is the team's call, GENESIS.md, "Strong opinions on what, open on how").

**nexus-flow reads one thing inside the file:** the rules on what comes back to the owner (see "The rules on what comes back to the owner"). Everything else is text for agents and people, and its shape is the team's.

### Which copy is the truth

The file in git is the truth (NEX-14). nexus-flow keeps one copy of it in NoCentralDB, for readers that have no checkout: it is written only from the base branch in git, never edited, and nothing in nexus-flow writes it back into git (NXS-426; see "The copy in the repository space"). nexus-flow keeps no other copy and no cache of it. Three kinds of reader use three copies, the first two as for the factory's files (RFC 0006, "Which copy is the truth"):

- **A session reads its working tree.** An agent reads `factory/GENESIS.md` as it is checked out where the session runs, local changes included. A branch can therefore draft a change to GENESIS and work under it before it merges, and a session on an old branch works under the GENESIS of that branch.
- **What judges a pull request reads the base branch.** Whatever checks a pull request against the rules in GENESIS reads `factory/GENESIS.md` from the commit the base branch points at (`[git] base` in `nexus-flow.toml`, RFC 0001), never from the pull request's head. A pull request that loosens a rule on what comes back to the owner is judged by the rule it would replace.
- **A reader without a checkout reads the copy in the repository space.** manufakt.io reads the newest copy through the seam, as it reads tickets and decisions, and learns from it which commit of the base branch it shows. Nothing that decides anything reads the copy: no session works under it, and the merge gate reads the base branch in git.

### How a change reaches the owner

GENESIS changes only through a pull request, like code. nexus-flow adds no approval of its own: the owner's approval is the code owners' review the forge already enforces, and the merge gate's decision on top of it (GENESIS.md, "The merge gate", step 1). For that, `factory/GENESIS.md` must be under CODEOWNERS with the owner as its code owner, as it is in this repository (`.github/CODEOWNERS`).

**CODEOWNERS is reported, never written.** `nxs genesis create` reads the repository's CODEOWNERS file in the places and order GitHub looks for it (`.github/CODEOWNERS`, `CODEOWNERS`, `docs/CODEOWNERS`), as `nxs factory install` does (RFC 0006), and reports whether a rule in it covers `factory/GENESIS.md`. It never writes CODEOWNERS: that file is the team's own, and a change to it comes back to the owner (GENESIS.md, "What has to come back through me").

An agent may propose a change to GENESIS, preferably after the owner decided it in a ticket (GENESIS.md, "The merge gate"); it merges only with the owner's approving review.

*Not taken:* an approval kept inside nexus-flow, such as an owner's signature on a record in NoCentralDB (NEX-14 decided against it: the owner's approval would have to be rebuilt beside the forge's, which already enforces it).

### How an agent reads it

An agent reads `factory/GENESIS.md` from the working tree with its own file tools, as it reads code. `nxs` has no command that prints it: a file read is already local, deterministic and needs no network (principle 3), and the module starts with `nxs genesis create` alone (NEX-33). A session's instructions, such as a repository's `AGENTS.md` and the role files, name the path.

An agent never reads the copy in the repository space: its working tree holds the file, which may be newer than the copy and is the one its branch works under.

*Not taken:* `nxs genesis show` (it would print the same bytes a file read returns, and one more command is one more surface the owner decides); and reading GENESIS out of NoCentralDB (NEX-14).

### The copy in the repository space

manufakt.io shows a repository's tickets, decisions, goals and GENESIS (NXS-426). It has no checkout: it opens the repository space by id and reads its own member database through the seam, with no read on a server (RFC 0001, "The library seam"; RFC 0007, "What manufakt.io reads"). So nexus-flow writes a copy of the base branch's GENESIS into the repository space, and manufakt.io reads it there like everything else it shows. A view that reads GitHub was not taken: it would give manufakt.io a second source beside the space, and a GitHub dependency for one view (NXS-426).

**What is copied.** The bytes of `factory/GENESIS.md` as the base branch's newest commit that changed the file left them. The base branch is `[git] base` in `nexus-flow.toml` (RFC 0001), read from the local git as the last `git fetch` brought it, and never fetched, as "on main" is (RFC 0001, "Derived state"): the remote-tracking branches `refs/remotes/*/<base>`, and the local branch `refs/heads/<base>` only when the repository has no remote-tracking branch of that name. A commit on a local base branch that was never pushed is therefore never copied as the base branch's GENESIS. The commit is found through the file's history (`git log -1` over those branches, limited to `factory/GENESIS.md`), so a commit that leaves GENESIS alone writes no new copy, and two members that read the same base branch find the same commit and copy the same bytes. The working tree and the index are never read for the copy.

**The collection.** `genesisCopy`, in the repository space only; the storage crate refuses it in any other space with `not_a_repository_space` (RFC 0001, "The model"). One object is one copy, and it is never written again:

| Field | Type | Meaning |
| --- | --- | --- |
| `text` | `nc.string()` | The file's content: its bytes as UTF-8 text, unchanged (line endings included) |
| `sha256` | `nc.string()` | The SHA-256 of those bytes, 64 lowercase hex digits |
| `commit` | `nc.string()` | The full object id of the base branch's newest commit that changed the file |
| `committedAt` | `nc.string()` | That commit's committer date, in UTC, `YYYY-MM-DDTHH:MM:SSZ` |
| `subject` | `nc.string()` | That commit's title, as git's `%s` writes it, such as `NXS-426: … (#452)` |
| `base` | `nc.string()` | The base branch it was read from, such as `main` |
| `copiedAt` | `nc.string()` | When the copy was written, in UTC, `YYYY-MM-DDTHH:MM:SSZ`, by the writer's clock |
| `author` | `nc.string()` | The member id of the writing member: RFC 0001's author stop-gap |

One index, `genesisCopy.byCommittedAt` (`committedAt` descending, then `commit` descending, `scope: "space"`), serves every read. A file that is not valid UTF-8 is not copied: the write fails with `validation` and names the file.

**A new object per copy.** NoCentralDB merges concurrent writes to one object field by field (NoCentralDB RFC 0004, "Basic values"), so two members that wrote two versions of one object at once could leave the text of one commit beside the commit id of the other. A new object per copy keeps every copy whole, and keeps the earlier versions readable (principle 4). It costs one object each time GENESIS changes on the base branch, which happens only through a pull request the owner reviews. Two members that copy the same commit at once write two objects with the same content, and a reader gets the same answer from either. *Not taken:* one object, rewritten with each change (the mixing above, and an old version is gone).

**Which copy a reader gets.** The newest: the first copy through `byCommittedAt`, the one copied from the most recent change. It tells the reader how current it is through `commit`, `committedAt` and `subject`: it is GENESIS as that commit left it. It cannot say whether the base branch changed GENESIS since: it is as fresh as the last `git fetch` and the last sync of the member that wrote it, and the last sync of the reader.

**When it is written.** `nxs genesis copy` writes it, and so does every `nxs sync` before it waits for the relay, for every member with a checkout of the repository, its sessions included (see "Open questions", 1). The write compares with the member's local copy of the space and never waits for the network. It writes nothing when that is not needed:

| The newest copy in the local copy of the space | State | What is written |
| --- | --- | --- |
| None, or one from a change older than the one found | `copied` | A new copy |
| One with the same `commit` | `current` | Nothing |
| One from a change newer than the one found: this member's git is behind | `behind` | Nothing |
| Any, while the base branch is missing from the local git or has no `factory/GENESIS.md` | `missing` | Nothing |

"Older" and "newer" compare `committedAt`, then `commit`. A member whose local copy has not synced the newest copy yet may write a copy another member already wrote; that is the harmless duplicate above.

**Who writes it.** NoCentralDB grants rights per space, not per collection (NoCentralDB RFC 0008), so every writer of the repository space can write a copy, as it can write a ticket or a decision (RFC 0001, "Roles in a space"). nexus-flow writes one only from git, in `Engine::genesis_copy`, and the seam has no write that takes a text. manufakt.io has no checkout, so it never writes one. Every member of the repository space reads the copies.

**Output.** `nxs genesis copy` prints, as JSON by default and as Markdown with `--md`:

```json
{
  "state": "copied",
  "copy": {
    "commit": "0f3c…",
    "committed_at": "2026-12-10T14:02:11Z",
    "subject": "NXS-426: RFC 0004 designs a copy of GENESIS in the repository space (#452)",
    "base": "main",
    "sha256": "9a1e…",
    "copied_at": "2026-12-10T14:05:40Z",
    "author": "…"
  }
}
```

`state` is one of the four above. `copy` is the copy written for `copied`, and otherwise the newest copy in the local copy of the space, or `null` when it holds none; the report leaves out the text. `nxs sync` prints the same report under a `genesis` key. A copy that fails, such as a file that is not UTF-8 or a machine without git, does not fail the sync: `genesis` is then `null`, and the reason goes to standard error.

*Not taken:* `nxs genesis copy` alone, which someone has to remember after every merge that changes GENESIS, and a workflow on the base branch that writes the copy (it would need a member key in CI, a secret the workflows do not hold today); both are options in "Open questions", 1.


### The rules on what comes back to the owner

A team's GENESIS says which work comes back to the owner before it merges, as this repository's does in "What has to come back through me". The merge gate checks each of these rules the way it checks the merge rules: a sub-agent reports, per rule, whether the pull request meets it, and a script decides (GENESIS.md, "The merge gate"). For the script to know that every rule got a verdict, the list of rules must come out of the file the same way every time, not from a model's reading of it.

**The rules are a marked list in GENESIS.md.** The rules sit in the team's GENESIS, in the words the owner reviews, as one Markdown list: each top-level item is one rule, and items nested under it belong to it. A marker comment on the line before the list marks it, so a script finds it whatever the team calls the section (decided by the owner, NEX-70):

```markdown
## What has to come back through me

<!-- nexus-flow: owner-rules -->
- Anything a user sees first: command names and their output contract, …
- A change to a stored format, or the migration from v1 to NoCentralDB.
```

The marker survives a renamed or translated heading, it sits in the same file and the same diff the owner reviews, and it needs no setting. It does not show in rendered Markdown, so an agent editing the section can delete it without seeing it; the merge gate then reserves every pull request for the owner until it is restored (see below).

**Reading the rules is deterministic.** Given the bytes of `factory/GENESIS.md`, the mark is a line that reads exactly `<!-- nexus-flow: owner-rules -->`, apart from surrounding whitespace, outside a fenced code block, and the rules come from the list that follows the mark directly: a CommonMark list whose first item starts on the first line after the mark that is not blank (decided by the owner, NEX-77; RFC 0010, "The rules from GENESIS"). The rules are its top-level items, in their order, each with its text as written, nested items included. Any other line there, such as a paragraph or a heading, means the mark has no list after it, so a list further down the file is never read as the rules once the list under the mark is deleted. A file with no mark, more than one mark, or a mark with no list after it has no readable rules, and that is a state of its own, not an empty list.

**When the rules cannot be read, the owner reviews.** A missing file, a missing or doubled mark, or a mark with no list must never let a pull request merge without the owner. This RFC sets that as a requirement on RFC 0010, the merge gate's RFC (NEX-72), which designs the script that reads the rules, the command or seam it reads them through, and how its JSON names each rule. The base branch's copy is the one read (see "Which copy is the truth").

*Not taken* (decided by the owner, NEX-70): a fixed heading, the one the template uses (the team could no longer name or translate the section, against "Strong opinions on what, open on how", and this repository's GENESIS would have to rename its own); and the heading named in `nexus-flow.toml` (renaming the section without changing the setting loses the rules, and the owner would review a second file together with GENESIS.md). Also not taken: the gate's sub-agent reading the whole GENESIS and listing the rules it finds (the list itself would be a model's judgement, and a rule could be skipped without anyone seeing it); and a separate rules file beside GENESIS, such as one under `factory/merge-gate/` (the rules would then live apart from the product description that gives them their reasons, and the owner would review two texts that can disagree).

### Installing the template

nexus-flow ships a GENESIS template and a guide for filling it in (GENESIS.md, the `genesis` row). Their text is a default template, which the owner decides in its own ticket; this RFC decides how they are kept and installed.

**Where nexus-flow keeps them.** In nexus-flow's source tree under `templates/genesis/` (`GENESIS.md`, `genesis-guide.md`), embedded in `nxs` at build time, so creating a GENESIS needs no network. Beside them, `templates/genesis/shipped.toml` lists the SHA-256 of every version of the guide nexus-flow has ever shipped, in the format of RFC 0006's `templates/factory/shipped.toml`; the template has no entry there, because nexus-flow never updates a GENESIS. The template carries the mark for the rules on what comes back to the owner, with the template's default rules under it.

**`nxs genesis create`** writes `factory/GENESIS.md` from the template, only where none exists, and installs the guide (see "The guide" below). It is the only thing in nexus-flow that ever writes either path:

| The repository's `factory/GENESIS.md` | State | What `create` does |
| --- | --- | --- |
| Missing from the working tree, and tracked neither in the index, in `HEAD`, nor on the base branch | `written` | Writes the template, creating `factory/` if needed |
| Present, with any content, the template's included | `team` | Nothing |
| Missing from the working tree, but tracked in the index, in `HEAD` or on the base branch | `tracked` | Nothing, and exits non-zero: the file was deleted or not checked out, and writing the template would replace the team's text in the next commit. The error names the file and says to restore it from git |
| A file whose name differs from `GENESIS.md` only in case is present in `factory/` | `team` | Nothing; the report names the file it found |

The write never replaces anything: it creates the file only if the path is free at the moment of writing (an exclusive create, which also fails on a symbolic link, dangling or not), so a GENESIS that appears between the check and the write is kept. It never commits: what it writes lands in the working tree and reaches the base branch through a pull request, which CODEOWNERS sends to the owner.

**A GENESIS is never updated by nexus-flow.** Once the file exists it is the team's, even while it still reads exactly like the template. `create` has no option that writes over it, `--update` included, and no other command, upgrade or migration writes, renames or deletes it: not `nxs init`, not `nxs factory install` (RFC 0006), not `nxs migrate` (RFC 0008). A newer template reaches a team through the release notes, and the team changes its own file in a pull request if it wants to.

*Not taken:* recognising an unchanged template by its hash and replacing it with a newer one on request, as RFC 0006 does for the factory's defaults (a GENESIS that still reads like the template describes no product yet, so there is nothing an update would keep current, and the hash machinery would earn nothing); and merging a team's text with a newer template (the result is a product description nobody wrote).

**The guide.** `nxs genesis create` installs the guide as `factory/genesis-guide.md`, under RFC 0006's rules for shipped defaults (decided by the owner, NEX-71): it compares the repository's file with the guide's shipped versions in `templates/genesis/shipped.toml`, after turning CRLF into LF on both sides, and reports the same states as `nxs factory install` (RFC 0006, "Installing the shipped defaults"). It writes the current guide when the file is missing (`written`); with `--update`, it replaces a file identical to an earlier shipped guide (`older_default`, then `updated`); and it never touches a guide the team changed (`team`), nor one whose path is retired (`retired`). Unlike GENESIS, the guide is nexus-flow's text, which a team rarely changes, so keeping it current is worth that rule, and every agent reads it locally. `--update` applies to the guide only and never to `factory/GENESIS.md`. The guide needs no code owner: it holds no rule.

*Not taken* (decided by the owner, NEX-71): the guide as comments inside the template (it would live in the team's file, never get newer, and be gone once the team deletes the comments); and the guide only in nexus-flow's online documentation (an agent would have to fetch it, which a cloud container's network may not allow, and its version may not match the `nxs` installed). Also not taken: listing the guide among RFC 0006's factory defaults, so that `nxs factory install` writes it (a file of the `genesis` module would be installed by the `factory` module's command, and RFC 0006 would have to change for it).

**`nxs init`** (RFC 0001) runs `nxs genesis create` after `nxs factory install`, without `--update`, so a new factory has a GENESIS to fill in on day one, which its roles and FACTORY.md can point at. Its JSON carries the genesis report under a `genesis` key, as RFC 0006 says (NEX-243). On an upgrade of nexus-flow nothing is installed until someone runs `nxs genesis create`.

**Finding the repository.** `create` finds the repository's root as RFC 0001 does, from the working directory up to the folder holding `nexus-flow.toml`. Without one it exits non-zero and says to run `nxs init`. It opens no NoCentralDB database: it touches only files and the local git.

**Output.** JSON by default, Markdown with `--md`, files ordered by path, bytewise:

```json
{
  "files": [
    { "path": "factory/GENESIS.md", "state": "written" },
    { "path": "factory/genesis-guide.md", "state": "written" }
  ],
  "codeowners": {
    "file": ".github/CODEOWNERS",
    "uncovered": ["factory/GENESIS.md"]
  }
}
```

`files` has the shape of `nxs factory install`'s report. The `state` of `factory/GENESIS.md` is `written`, `team` or `tracked`; the guide's is one of RFC 0006's states (`written`, `current`, `older_default`, `updated`, `team`, `retired`). A `team` entry for GENESIS found under another case carries `found`, the path as it is on disk. `codeowners` is `null` when the repository has no CODEOWNERS file, and `uncovered` names `factory/GENESIS.md` when no rule covers it; the guide is not checked. The `tracked` case exits non-zero with this report on standard output, so the caller sees which file is missing.

### Public surfaces this RFC brings

GENESIS.md reserves these for the owner:

- **Commands:** `nxs genesis create [--update]` (`--update` for the guide only), which `nxs init` also runs, without `--update`; `nxs genesis copy`, which `nxs sync` also runs.
- **JSON output** of `nxs genesis create`: `files` (each with `path`, `state`: `written`, `team` or `tracked` for GENESIS, one of RFC 0006's states for the guide, and `found` where a case variant was found), `codeowners` (`file`, `uncovered`, or `null`). Of `nxs genesis copy`: `state` (`copied`, `current`, `behind`, `missing`) and `copy` (`commit`, `committed_at`, `subject`, `base`, `sha256`, `copied_at`, `author`, or `null`); the same report under `genesis` in `nxs sync`'s JSON, `null` when the copy failed.
- **Library seam** (the decision on CLI and library parity stays in force):
  - `Engine::genesis_create(repository: &Path, update: bool)`, the counterpart of `nxs genesis create`, returning the same report. It is an associated function that takes the repository and opens no NoCentralDB database, as the command opens none (see "Decisions").
  - `Engine::genesis_copy(&self) -> GenesisCopied`, the counterpart of `nxs genesis copy`, on an engine opened on a repository (`Engine::open`); on an engine without a checkout (`Engine::open_space` with no `git`) it fails with `no_workspace`. `Engine::sync` runs it as `nxs sync` does.
  - `Engine::genesis(&self) -> Option<GenesisCopy>`, the newest copy in the local copy of the repository space, its text included, or `None` when there is none. It reads the local copy only, works on an engine opened by `Engine::open_space` without a checkout, and is what manufakt.io calls. `GenesisCopy` carries the fields of the collection in snake case. A view redraws when a copy arrives through `Engine::subscribe` (RFC 0001).
- **Stored formats:** `factory/GENESIS.md` as the fixed path of a team's GENESIS; the mark `<!-- nexus-flow: owner-rules -->` and the rule that reads the list directly after it; `factory/genesis-guide.md` as the guide's path; `templates/genesis/shipped.toml` in RFC 0006's format; the collection `genesisCopy` and its index `byCommittedAt`, in `model/genesis.ts`.

### What nexus-flow needs from NoCentralDB

Nothing new. The copy is one collection of strings with one index in a space, which NoCentralDB offers (NoCentralDB RFC 0005). A GENESIS is larger than one sync message (this repository's is about 36 KB); NoCentralDB carries a change too large for one message through the relay's upload URL, so nexus-flow sets no size limit of its own.

### What the build must prove

The coding ticket that builds `nxs genesis create` proves the no-overwrite guarantee with tests at the seam (`Engine::genesis_create`), each of which must fail if the guarantee is broken: an existing `factory/GENESIS.md` with arbitrary bytes, the template's included, is unchanged after `create`, after `create --update`, after `nxs factory install --update` and after `nxs init`; a guide the team changed is unchanged after `create --update`; a GENESIS deleted from the working tree but tracked in `HEAD`, or only on the base branch, is reported `tracked`, nothing is written, and the exit is non-zero; a dangling symbolic link at the path is not followed; a `factory/genesis.md` on a case-sensitive file system blocks the write; and `nxs init` run twice leaves the file as the first run, or the team, left it.

The coding ticket that builds the copy proves it at the seam (`Engine::genesis_copy`, `Engine::genesis`), each test failing if its rule is broken: the copy holds the bytes of the base branch's remote-tracking branch, not of the working tree, the index or a local base-branch commit that was never pushed; a commit on the base branch that leaves GENESIS alone gives `current` and writes nothing; a newer change gives `copied`, and `Engine::genesis` then returns it, with its commit, date and subject; a member whose git is behind the newest copy gives `behind` and writes nothing; a base branch without the file gives `missing`; an engine opened by `Engine::open_space` without a checkout reads the copy and cannot write one; a copy written into a coordination space is refused with `not_a_repository_space`; and `nxs sync` writes the copy, and still syncs when the copy fails.

## What it does not do

- **It does not stop a session from editing GENESIS.** A session reads its working tree, so it can change GENESIS and act on the change at once. The guard is at the merge: the rules are read from the base branch, and the path is under CODEOWNERS. A repository without CODEOWNERS, or on a forge without it, has no such guard; `nxs genesis create` reports it but cannot make one.
- **It does not check what GENESIS says,** beyond finding the rules on what comes back to the owner. A GENESIS that is empty, still the template, or contradicts itself is the team's to find.
- **It does not judge a rule.** It only says how the rules are found; whether a pull request meets one is the merge gate's sub-agent's judgement (GENESIS.md, "Limits").
- **A lost mark sends every pull request to the owner.** If an edit removes or doubles the mark, the merge gate cannot read the rules and must reserve every pull request for the owner until the mark is restored. That is safe, and it is noisy.
- **It does not bring a newer template to a team.** A GENESIS, once created, never changes through nexus-flow; the team reads the release notes and changes its file itself.
- **It does not protect a GENESIS that git does not know.** A file that was never committed, then deleted, is gone from the working tree and from git alike, so `create` writes the template there; nothing of the team's is in git to overwrite.
- **The copy can lag behind the base branch.** It is written by a member with a checkout, from the base branch as its last `git fetch` brought it, and reaches manufakt.io with that member's next sync. Until a member with a fresh base branch runs `nxs sync` or `nxs genesis copy`, manufakt.io shows the GENESIS of the commit the copy names, and says which one.
- **A copy is only as trustworthy as its writer.** Every writer of the repository space can write a copy, and one that bypasses nexus-flow with NoCentralDB's SDK can write any text under any commit id, as it could write any ticket or decision. The copy names its writer and its commit, and a reader with the repository's git can compare `sha256` with the file at that commit; manufakt.io, without git, cannot.
- **A GENESIS deleted from the base branch keeps its last copy.** The copy reports `missing` and writes nothing, so manufakt.io goes on showing the last copied version. Deleting GENESIS is a pull request the owner reviews.
- **No change to the copy reaches git.** The copy cannot be edited through nexus-flow, and nothing reads it back into the file.
- **A team that changes its base branch changes which rules judge a pull request.** The rules are read from whatever `[git] base` names.

## Migration

Nothing to migrate. v1 has no genesis module and stores no product description. A repository that already keeps a `factory/GENESIS.md`, such as this one or nocentraldb, keeps it: `nxs genesis create` and `nxs init` report it as `team` and write nothing. A repository that keeps its product description elsewhere moves it to `factory/GENESIS.md` itself, in a pull request.

To have the merge gate check its rules, such a repository adds the mark before its list of rules on what comes back to the owner, in a pull request the owner reviews. Until it does, the gate reads no rules from it and reserves every pull request for the owner (see "The rules on what comes back to the owner").

The copy needs no migration either: a repository space holds no copy until the first `nxs sync` or `nxs genesis copy` of a version that has the collection writes one, and `Engine::genesis` returns `None` until then.

## Open questions

The owner answered the questions of the first version on 2026-11-20 (NEX-70, NEX-71), and the answers are written into the text above. The copy (NXS-426) leaves one:

1. **When is the copy written?** (a) `nxs genesis copy`, and every `nxs sync` of a member with a checkout, sessions included, so the copy follows the base branch without anyone remembering a step; `nxs sync`'s JSON gains `genesis`. (b) Only `nxs genesis copy`, which pm runs after each merge that changes GENESIS; `nxs sync` is unchanged, and the copy lags whenever the step is forgotten. (c) A workflow on pushes to the base branch, which runs `nxs genesis copy`; it needs a member of the repository space with its key as a CI secret, and a change to the workflows, which comes back to the owner. Recommendation: (a), which the text above describes.

## Decisions

- **The rules are the list directly after the mark** ("The rules on what comes back to the owner"). Decided by the owner on 2026-11-20 (NEX-77), with RFC 0010 (#171). This narrows "the first list after the mark": only blank lines may stand between the mark and the list's first item. Why: if the list under the mark is deleted, the merge gate must read no rules and send every pull request to the owner, not read some later list in GENESIS as the rules, silently. *Not taken:* the first list anywhere after the mark, which matched this RFC's words most literally.

- **`Engine::genesis_create` takes the repository and opens no database** ("Public surfaces this RFC brings"). Decided by the owner on 2026-11-25 (NEX-232), with RFC 0010. Why: the command opens no NoCentralDB database and touches only files and the local git, so a method on an open `Engine` would need a key store and a member database the command never uses; an associated function with the command's own inputs keeps CLI and library giving the same report, as `Engine::sync_status` does (NEX-102). *Not taken:* a free function outside `Engine`; a method on an open `Engine`, as first written.

- **nexus-flow writes a copy of GENESIS into the repository space** ("Which copy is the truth", "The copy in the repository space"). Decided by the owner on 2026-12-10 (NXS-426). The file in git stays the truth; the copy is written only from the base branch and never flows back. Why: the owner wants to see a repository's GENESIS in manufakt.io beside its tickets and decisions, and manufakt.io reads what the seam serves from the space, with no checkout. This replaces "NoCentralDB holds nothing of it for now", which NEX-14 had decided with such a mirror foreseen. *Not taken:* manufakt.io reading `factory/GENESIS.md` from GitHub, which would give it a second source beside the space and a GitHub dependency for one view.

## History

- 2026-11-17: published as a draft in #163.
- 2026-11-20: decided by the owner (NEX-70, NEX-71), in #163.
- 2026-11-20: the list of rules narrowed to the one directly after the mark, from RFC 0010 (see "Decisions"), in #173 (NEX-83).
- 2026-11-25: the owner's answer to NEX-232 (`Engine::genesis_create` takes the repository and opens no database) written into the text.
- 2026-12-10: a copy of the base branch's GENESIS in the repository space, for manufakt.io (see "Decisions"), with `nxs genesis copy` and `Engine::genesis`, in #452 (NXS-426).
