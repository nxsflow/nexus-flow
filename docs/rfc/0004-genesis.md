# RFC 0004: Genesis storage

Status: Decided (2026-11-20)

This RFC designs where the `genesis` module keeps a team's product description, its GENESIS, and how nexus-flow installs the template and the guide it ships beside it. It follows `factory/GENESIS.md`, "What we build" (the `genesis` row: the product, what we build, for whom, principles, no-gos, trade-offs and what goes back to the owner, stored in git, shipped with a template, a guide and `nxs genesis create`) and the no-go "Never overwrite a team's own GENESIS … on install or upgrade". It says where a GENESIS lives and which copy is the truth, how a change to it reaches the owner, how an agent reads it, how the rules on what comes back to the owner are kept so the merge gate can find them, how `nxs genesis create` installs the template and the guide without ever writing over a team's own text, and how GENESIS is kept as rich text in the repository space, so manufakt.io can show it, with edits made there reaching the local file. Now that it is decided, a coding ticket can build `nxs genesis create`, GENESIS in the space and their library counterparts.

## What it solves

A team that lets agents work for days needs its product written down where every agent reads it and the owner reviews every change (GENESIS.md, "What we build"). Today each repository that runs a factory keeps such a file by hand: this one in `factory/GENESIS.md`, nocentraldb in its own `factory/`. v1 has no genesis module; v2 makes it one, which is mostly its template and guide and starts with a single command (decision of 2026-11-15, NEX-33, "genesis is a template and a guide, with a small module that starts with nxs genesis create").

The owner and the agents need from the genesis storage:

- **One file, at one path, in every repository**, so that every role's instructions can point at it and every agent finds it without asking.
- **A change only through the owner's review.** GENESIS says what to build and what comes back to the owner, so an agent must not be able to change it on its own (principle 1).
- **Reads that never wait for the network** (principle 3).
- **Rules on what comes back to the owner that a script can find**, so the merge gate checks every one of them and can tell when one is missing (GENESIS.md, "The merge gate": "The rules in a team's GENESIS on what comes back to the owner are checked the same way").
- **A template that never overwrites a team's own text**, on install and on every upgrade of nexus-flow.
- **A GENESIS that manufakt.io can show** beside the repository's tickets and decisions, read like them from the repository space, with no checkout and no GitHub, and saying which commit of the base branch it last took a change from; and, once manufakt.io can edit it, edits that reach every checkout's file and the base branch only through the owner's review.

The owner decided the main choice before this RFC was written, and the text below carries it: a team's GENESIS stays a file in git, and the file is the truth; `nxs` reads it from the working tree (NEX-14; decision of 2026-11-15, "A team's GENESIS and factory files stay in git, and the files are the truth"). The owner decided the two choices this RFC left open on 2026-11-20: the rules on what comes back to the owner are the list after a marker comment (NEX-70), and `nxs genesis create` installs the guide as a shipped default under RFC 0006's rules (NEX-71). On 2026-12-10 the owner decided that nexus-flow keeps GENESIS in the repository space as well, so manufakt.io can show it, and that the file in git stays the truth (NXS-426), the mirror NEX-14 had foreseen for when manufakt.io needs to read it. On 2026-12-11 the owner decided how (NXS-426): as rich text, written as changes and never as full copies, by `nxs genesis copy` and every `nxs sync`, and with edits made in the space written back into the local file, which the sync's output announces.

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

The file in git is the truth (NEX-14). nexus-flow keeps GENESIS in NoCentralDB as well, as rich text, for readers that have no checkout: changes from the base branch are written into it, edits made in it reach the working trees, and nothing in nexus-flow commits or pushes, so an edit reaches the base branch only through a pull request (NXS-426; see "GENESIS in the repository space"). nexus-flow keeps no other copy and no cache of it. Three kinds of reader use three copies, the first two as for the factory's files (RFC 0006, "Which copy is the truth"):

- **A session reads its working tree.** An agent reads `factory/GENESIS.md` as it is checked out where the session runs, local changes included. A branch can therefore draft a change to GENESIS and work under it before it merges, and a session on an old branch works under the GENESIS of that branch.
- **What judges a pull request reads the base branch.** Whatever checks a pull request against the rules in GENESIS reads `factory/GENESIS.md` from the commit the base branch points at (`[git] base` in `nexus-flow.toml`, RFC 0001), never from the pull request's head. A pull request that loosens a rule on what comes back to the owner is judged by the rule it would replace.
- **A reader without a checkout reads GENESIS in the repository space.** manufakt.io reads it through the seam, as it reads tickets and decisions, and learns from it which commit of the base branch it last took a change from. Nothing that decides anything reads it there: a session works under its working tree, and the merge gate reads the base branch in git.

### How a change reaches the owner

GENESIS changes only through a pull request, like code. nexus-flow adds no approval of its own: the owner's approval is the code owners' review the forge already enforces, and the merge gate's decision on top of it (GENESIS.md, "The merge gate", step 1). For that, `factory/GENESIS.md` must be under CODEOWNERS with the owner as its code owner, as it is in this repository (`.github/CODEOWNERS`).

**CODEOWNERS is reported, never written.** `nxs genesis create` reads the repository's CODEOWNERS file in the places and order GitHub looks for it (`.github/CODEOWNERS`, `CODEOWNERS`, `docs/CODEOWNERS`), as `nxs factory install` does (RFC 0006), and reports whether a rule in it covers `factory/GENESIS.md`. It never writes CODEOWNERS: that file is the team's own, and a change to it comes back to the owner (GENESIS.md, "What has to come back through me").

An agent may propose a change to GENESIS, preferably after the owner decided it in a ticket (GENESIS.md, "The merge gate"); it merges only with the owner's approving review.

*Not taken:* an approval kept inside nexus-flow, such as an owner's signature on a record in NoCentralDB (NEX-14 decided against it: the owner's approval would have to be rebuilt beside the forge's, which already enforces it).

### How an agent reads it

An agent reads `factory/GENESIS.md` from the working tree with its own file tools, as it reads code. `nxs` has no command that prints it: a file read is already local, deterministic and needs no network (principle 3), and the module starts with `nxs genesis create` alone (NEX-33). A session's instructions, such as a repository's `AGENTS.md` and the role files, name the path.

An agent never reads GENESIS in the repository space: its working tree holds the file, the one its branch works under. An edit made in the space reaches that file through `nxs sync`, which says so in its output (see "GENESIS in the repository space").

*Not taken:* `nxs genesis show` (it would print the same bytes a file read returns, and one more command is one more surface the owner decides); and reading GENESIS out of NoCentralDB (NEX-14).

### GENESIS in the repository space

manufakt.io shows a repository's tickets, decisions, goals and GENESIS (NXS-426). It has no checkout: it opens the repository space by id and reads its own member database through the seam, with no read on a server (RFC 0001, "The library seam"; RFC 0007, "What manufakt.io reads"). So nexus-flow keeps GENESIS in the repository space as well, and manufakt.io reads it there like everything else it shows. A view that reads GitHub was not taken: it would give manufakt.io a second source beside the space, and a GitHub dependency for one view (NXS-426).

**Rich text, written as changes** (decided by the owner on 2026-12-11, NXS-426). GENESIS is Markdown, so the space keeps it as rich text: a rich-text field of NoCentralDB (NoCentralDB RFC 0013), whose document merges concurrent edits character by character. The field's history holds only what changed: nexus-flow writes the whole file once, when the field is empty, and from then on writes each change from git as the smallest edit of the blocks it touches (NoCentralDB RFC 0013, "An agent: anchored edits"), never a second full copy. A person who edits GENESIS in manufakt.io, once its editor can, edits the same document; to them, nexus-flow's changes look like a second person revising at the same time, and to nexus-flow theirs do. *Not taken:* a new string object per version of the file, which stores the whole file again with every change and cannot be edited by two at once.

**The collection.** `genesisText`, in the repository space only; the storage crate refuses it in any other space with `not_a_repository_space` (RFC 0001, "The model"). A space holds one GENESIS object:

| Field | Type | Meaning |
| --- | --- | --- |
| `body` | `nc.richText()`, its vocabulary declaring `nexusFlowOwnerRules` | GENESIS, as rich text |
| `commit` | `nc.string()` | The full object id of the base branch's commit whose GENESIS the body last took changes from |
| `committedAt` | `nc.string()` | That commit's committer date, in UTC, `YYYY-MM-DDTHH:MM:SSZ` |
| `subject` | `nc.string()` | That commit's title, as git's `%s` writes it, such as `NXS-426: … (#452)` |
| `base` | `nc.string()` | The base branch it was read from, such as `main` |
| `copiedAt` | `nc.string()` | When nexus-flow last wrote a change from git into the body, in UTC, by the writer's clock |
| `author` | `nc.string()` | The member id of the member that wrote that change: RFC 0001's author stop-gap |
| `createdAt` | `nc.string()` | When the object was created, in UTC; written once |

One index, `genesisText.byCreatedAt` (`createdAt`, then the object id, `scope: "space"`), finds the object. Should two objects ever exist, such as from two of the owner's devices whose first writes crossed, the space's GENESIS is the one created first, ties broken by the smaller object id, and the other is never read or written again.

**From git into the space.** The source is `factory/GENESIS.md` on the base branch, never the working tree or the index. The base branch is `[git] base` in `nexus-flow.toml` (RFC 0001), read from the local git as the last `git fetch` brought it, and never fetched, as "on main" is (RFC 0001, "Derived state"): the remote-tracking branches `refs/remotes/*/<base>`, and the local branch `refs/heads/<base>` only when the repository has no remote-tracking branch of that name, so a commit nobody pushed is never taken for the base branch. The commit is the base branch's newest commit that changed the file (`git log -1` over those branches, limited to `factory/GENESIS.md`), so a commit that leaves GENESIS alone changes nothing.

nexus-flow writes the change from the file at the body's `commit` to the file at the newest commit, as a three-way merge onto the body as it stands: a block the body still holds as the old file had it takes the new file's form; a block the body already holds as the new file has it is left alone, so a change that reached the base branch from the space is not written twice; a block that was edited in the space and changed differently on the base branch takes the base branch's form, because the file is the truth, and the edit made in the space stays readable in the field's history. Then `commit`, `committedAt`, `subject`, `base`, `copiedAt` and `author` are set. Blocks are compared as NoCentralDB's rendering writes them (CommonMark with GitHub's tables, strikethrough and task lists; NoCentralDB RFC 0013, "Reading"), so a difference of spelling only, such as `*` or `-` before a list item, is no change.

**From the space into the local file** (decided by the owner on 2026-12-11, NXS-426). An edit made in the space, in manufakt.io, reaches the checkouts: after the step above, nexus-flow writes into the working tree's `factory/GENESIS.md` every block in which the body differs from the base branch's file at `commit`, where the working tree still holds that block as the base branch has it. A block the working tree already holds as the body does is left alone. A block changed both in the working tree and in the space is not written: the session's own change wins in its working tree, and the report names the file. Every block nexus-flow does not write keeps its bytes, so the file's diff shows only the edit; a written block takes the form NoCentralDB's rendering gives it.

**How this keeps the file the truth.** The file on the base branch stays the truth (NEX-14; NXS-426), and `factory/GENESIS.md` stays under CODEOWNERS. nexus-flow never commits, stages or pushes: an edit made in the space lands in a working tree as an uncommitted change of `factory/GENESIS.md`, exactly as if a person had typed it there, and reaches the base branch only through a pull request, which the code owners' review sends to the owner. Until it merges, the space holds text the base branch does not, the merge gate still reads the base branch, and the body's `commit` names the last change the space took from git. Once the pull request merges, the step from git into the space finds the change already in the body and writes nothing.

**When it is written** (decided by the owner on 2026-12-11, NXS-426). `nxs genesis copy` runs the steps, and so does every `nxs sync` of a member with a checkout, sessions included: once it has pulled what the relay holds, so that it merges onto the newest body it can see, and before it waits for its own writes to go out. Neither step waits for the network beyond that. A member whose base branch is older than the body's `commit` (its git is behind) writes nothing in either direction. A file the rich text cannot hold is not written into the space: one with an image or with HTML other than the mark (NoCentralDB RFC 0013 refuses both), and, until NoCentralDB can write it, one with the mark (see "The mark in the space").

**One writer from git** (decided by the owner on 2026-12-11, NXS-426). A change from git is an insertion into rich text, so two members that wrote the same change before seeing each other's write would insert it twice, and the duplicate would reach every working tree. So only one member writes changes from git into the space: the repository's pm, the member whose role record in the repository space reads `pm` (RFC 0001, "The role record"); in a repository space with no current pm member, the owner's devices. Every other member's `nxs sync` and `nxs genesis copy` run only the step from the space into the local file, and report `space: not_writer`. The body therefore lags while the writer does not sync. *Not taken:* every member with a checkout writing changes from git, which duplicates a change whenever two syncs run within seconds of a merge.

**Who can edit it.** NoCentralDB grants rights per space, not per collection (NoCentralDB RFC 0008), so every writer of the repository space can edit the body, as it can write a ticket or a decision (RFC 0001, "Roles in a space"). nexus-flow writes changes from git only in `Engine::genesis_copy`, and its seam has no write that takes a text; manufakt.io edits the body through NoCentralDB's own editor binding (NoCentralDB RFC 0013, "An editor: the binding"). Every member of the repository space reads it.

**The mark in the space** (decided by the owner on 2026-12-11, NXS-426). The mark of the rules on what comes back to the owner is an HTML comment (see "The rules on what comes back to the owner"), and the rich text holds no HTML comment. The body carries it as a node type of its own instead: `nexusFlowOwnerRules`, a block node with no content and no attributes, which stands where the mark's line stands. The field's vocabulary declares it (NoCentralDB RFC 0013; NOC-902), so it is part of the field's vocabulary, not a node outside it. The merge gate reads the base branch's file, never the body, but every edit made in the space reaches the file, so the mark must come back byte for byte, or the next pull request that carries such an edit would lose the rules:

- **Into the space,** a line that is the mark, as "The rules on what comes back to the owner" reads one (outside a fenced code block, apart from surrounding whitespace), becomes a `nexusFlowOwnerRules` node.
- **Out of the space,** NoCentralDB's rendering writes the node as an empty block tag with its name, since Markdown has no form for it (NoCentralDB RFC 0013, "Reading"): `<nexusFlowOwnerRules></nexusFlowOwnerRules>`, on a block of its own. nexus-flow writes that block into the file as the line `<!-- nexus-flow: owner-rules -->`, exactly, and `Engine::genesis` gives it the same way, so a reader of the Markdown never sees the tag. A block the space did not change keeps its bytes anyway, so an untouched mark is never rewritten.
- **In manufakt.io,** the editor shows the node as a marker that cannot be typed into, and someone can move or delete it as one piece. Deleting it is an edit like any other: it reaches the working trees, and the pull request that carries it to the base branch goes to the owner, as every pull request does while the gate reads no rules.

The SDK nexus-flow pins (0.4.0-beta.2) keeps such a node in a document and renders it as that tag, but cannot write it from Rust: a first document from Markdown refuses HTML, an anchored edit refuses one that adds, moves or drops a tag, and the Rust SDK has no editor binding (NoCentralDB RFC 0013, "The Rust SDK"). NOC-902 asks NoCentralDB to write, in a first document and in an anchored edit, an empty block tag whose name the field's vocabulary declares as that node, and to let an edit add, move and drop it, while a tag outside the vocabulary stays refused (see "What nexus-flow needs from NoCentralDB"). Until NOC-902 is met, a GENESIS with the mark gets `space: unsupported` and is not written into the space; this repository's GENESIS has no mark yet. manufakt.io's editor must know the node type too, so that it shows it and does not drop it on load; that is manufakt.io's to build. *Not taken:* the mark as a paragraph of plain text in the space (manufakt.io would show it as text, and an edit could break it without anyone seeing a mark); asking NoCentralDB to keep HTML comments as such (nexus-flow's own node needs nothing of NoCentralDB's rendering, and says what it is); and a mark that is not HTML (it changes this RFC's and RFC 0010's stored format and every GENESIS that has the mark).

**Output.** `nxs genesis copy` prints, as JSON by default and as Markdown with `--md`:

```json
{
  "space": "written",
  "file": "written",
  "path": "factory/GENESIS.md",
  "genesis": {
    "commit": "0f3c…",
    "committed_at": "2026-12-11T09:40:02Z",
    "subject": "NXS-426: RFC 0004 keeps GENESIS as rich text in the repository space (#452)",
    "base": "main",
    "copied_at": "2026-12-11T09:41:10Z",
    "author": "…"
  }
}
```

| Key | Value | Meaning |
| --- | --- | --- |
| `space` | `written` | A change from git was written into the body, or the body was created |
| | `current` | The body already holds the base branch's GENESIS |
| | `behind` | This member's base branch is older than the body's `commit`; nothing written in either direction |
| | `missing` | The base branch is missing from the local git, or has no `factory/GENESIS.md` |
| | `unsupported` | The file holds Markdown the rich text cannot hold, such as an image, or the mark while NoCentralDB cannot write it; nothing written |
| | `not_writer` | This member does not write changes from git (see "One writer from git") |
| `file` | `written` | Edits made in the space were written into the working tree's file |
| | `current` | The working tree holds every edit made in the space, or there is none |
| | `local_changes` | The working tree changed a block the space changed too; nothing written into it |
| | `skipped` | Nothing compared: `space` is `behind`, or there is no body |

`genesis` holds the body's fields without the text, or is `null` when the space holds no body. `nxs sync` prints the same report under a `genesis` key, so an agent sees in the output of the command it ran that `factory/GENESIS.md` changed in its working tree, and is not surprised by a change it did not make. `--md` says it in one line, such as "factory/GENESIS.md: edits from the space written into the working tree". A step that fails, such as on a machine without git, does not fail the sync: `genesis` is then `null`, and the reason goes to standard error.

*Not taken:* `nxs genesis copy` alone, which someone has to remember after every merge that changes GENESIS, and a workflow on the base branch that writes the change (it would need a member key in CI, a secret the workflows do not hold today; NXS-426).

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
- **JSON output** of `nxs genesis create`: `files` (each with `path`, `state`: `written`, `team` or `tracked` for GENESIS, one of RFC 0006's states for the guide, and `found` where a case variant was found), `codeowners` (`file`, `uncovered`, or `null`). Of `nxs genesis copy`: `space` (`written`, `current`, `behind`, `missing`, `unsupported`, `not_writer`), `file` (`written`, `current`, `local_changes`, `skipped`), `path`, and `genesis` (`commit`, `committed_at`, `subject`, `base`, `copied_at`, `author`, or `null`); the same report under `genesis` in `nxs sync`'s JSON, `null` when a step failed.
- **Library seam** (the decision on CLI and library parity stays in force):
  - `Engine::genesis_create(repository: &Path, update: bool)`, the counterpart of `nxs genesis create`, returning the same report. It is an associated function that takes the repository and opens no NoCentralDB database, as the command opens none (see "Decisions").
  - `Engine::genesis_copy(&self) -> GenesisCopied`, the counterpart of `nxs genesis copy`, on an engine opened on a repository (`Engine::open`); on an engine without a checkout (`Engine::open_space` with no `git`) it fails with `no_workspace`. `Engine::sync` runs it as `nxs sync` does, after pulling, and returns its report with the sync state.
  - `Engine::genesis(&self) -> Option<Genesis>`, GENESIS in the local copy of the repository space, or `None` when the space holds none. It reads the local copy only, works on an engine opened by `Engine::open_space` without a checkout, and is what manufakt.io calls. `Genesis` carries the body as Markdown, as NoCentralDB's rendering writes it (NoCentralDB RFC 0013, "Reading"), the object's id and the other fields of the collection in snake case. An editor opens the body through NoCentralDB's editor binding, by that id; nexus-flow's seam adds no write. A view redraws when the body changes through `Engine::subscribe` (RFC 0001).
- **Stored formats:** `factory/GENESIS.md` as the fixed path of a team's GENESIS; the mark `<!-- nexus-flow: owner-rules -->` and the rule that reads the list directly after it; `factory/genesis-guide.md` as the guide's path; `templates/genesis/shipped.toml` in RFC 0006's format; the collection `genesisText` with its rich-text field `body`, whose vocabulary declares the node `nexusFlowOwnerRules`, and its index `byCreatedAt`, in `model/genesis.ts`.

### What nexus-flow needs from NoCentralDB

Rich text (NoCentralDB RFC 0013), which the SDK nexus-flow pins (0.4.0-beta.2) builds: a rich-text field, its first document from Markdown, an agent's anchored edits (`RichTextEdit`), which write the smallest change, and its rendering as Markdown.

One requirement is new: **NOC-902**, filed with NoCentralDB's factory and waiting on its owner's decision, in no release yet. In the form NoCentralDB's pm recommends, which NoCentralDB RFC 0013 already foresees, an empty block tag whose name the field's vocabulary declares is written as that node, in a first document and in an anchored edit, and an edit may add, move and drop it; a tag outside the vocabulary stays refused. nexus-flow then declares `nexusFlowOwnerRules` in the vocabulary of `genesisText.body`, and writes the mark as `<nexusFlowOwnerRules></nexusFlowOwnerRules>` on a block of its own (see "The mark in the space"). It is an open dependency: until NOC-902 is met, a GENESIS with the mark stays `unsupported`, and everything else in this RFC works without it. The first document is larger than one sync message (this repository's GENESIS is about 36 KB); NoCentralDB carries a change too large for one message through the relay's upload URL, so nexus-flow sets no size limit of its own.

### What the build must prove

The coding ticket that builds `nxs genesis create` proves the no-overwrite guarantee with tests at the seam (`Engine::genesis_create`), each of which must fail if the guarantee is broken: an existing `factory/GENESIS.md` with arbitrary bytes, the template's included, is unchanged after `create`, after `create --update`, after `nxs factory install --update` and after `nxs init`; a guide the team changed is unchanged after `create --update`; a GENESIS deleted from the working tree but tracked in `HEAD`, or only on the base branch, is reported `tracked`, nothing is written, and the exit is non-zero; a dangling symbolic link at the path is not followed; a `factory/genesis.md` on a case-sensitive file system blocks the write; and `nxs init` run twice leaves the file as the first run, or the team, left it.

The coding ticket that builds GENESIS in the space proves it at the seam (`Engine::genesis_copy`, `Engine::genesis`), each test failing if its rule is broken: the body is taken from the base branch's remote-tracking branch, not from the working tree, the index or a local base-branch commit that was never pushed; a commit on the base branch that leaves GENESIS alone gives `current` and writes nothing; a change to one paragraph writes an edit of that paragraph only, and the field's history grows by that edit, not by the file; an edit made in the space and a different change of another block on the base branch both end up in the body; a change that reached the base branch from the space is not written twice; an edit made in the space is written into the working tree's file, every other byte of the file is unchanged, and the report says `file: written`; a block changed both in the working tree and in the space is left as the working tree has it, with `local_changes`; nothing is committed or staged; a member whose git is behind the body's `commit` writes nothing in either direction; a file with an image gives `unsupported`; a member that is not the writer from git (see "One writer from git") writes nothing into the space, reports `not_writer`, and still writes edits made in the space into its working tree; and, once NOC-902 is met: the mark becomes a `nexusFlowOwnerRules` node in the body, an edit made in the space next to it comes back into the file with the line `<!-- nexus-flow: owner-rules -->` byte for byte, and the rules the merge gate reads from that file are the same before and after; until then a file with the mark gives `unsupported`; an engine opened by `Engine::open_space` without a checkout reads the body and cannot run `genesis_copy`; a body written into a coordination space is refused with `not_a_repository_space`; and `nxs sync` reports the step, and still syncs when the step fails.

## What it does not do

- **It does not stop a session from editing GENESIS.** A session reads its working tree, so it can change GENESIS and act on the change at once. The guard is at the merge: the rules are read from the base branch, and the path is under CODEOWNERS. A repository without CODEOWNERS, or on a forge without it, has no such guard; `nxs genesis create` reports it but cannot make one.
- **It does not check what GENESIS says,** beyond finding the rules on what comes back to the owner. A GENESIS that is empty, still the template, or contradicts itself is the team's to find.
- **It does not judge a rule.** It only says how the rules are found; whether a pull request meets one is the merge gate's sub-agent's judgement (GENESIS.md, "Limits").
- **A lost mark sends every pull request to the owner.** If an edit removes or doubles the mark, the merge gate cannot read the rules and must reserve every pull request for the owner until the mark is restored. That is safe, and it is noisy.
- **It does not bring a newer template to a team.** A GENESIS, once created, never changes through nexus-flow; the team reads the release notes and changes its file itself.
- **It does not protect a GENESIS that git does not know.** A file that was never committed, then deleted, is gone from the working tree and from git alike, so `create` writes the template there; nothing of the team's is in git to overwrite.
- **GENESIS in the space can lag behind the base branch.** A change from git is written by a member with a checkout, from the base branch as its last `git fetch` brought it, and reaches manufakt.io with that member's next sync. Until then manufakt.io shows the body with the commit it last took a change from, and says which one.
- **The space can hold text the base branch does not.** An edit made in manufakt.io is in the body, and in the working trees it reached, until a pull request carries it to the base branch. Whether one does is the team's: nexus-flow never commits it, and a session that does not want it in its pull request leaves the file out of its commits. A session works under the edit as under any change in its working tree.
- **An edit made in the space can be overruled.** Where the base branch changes a block differently from an edit made in the space, the base branch's form is written into the body. The edit stays in the field's history, not in the body.
- **One writer means the body waits for it.** Only pm, or the owner's devices where there is no pm, write changes from git; while that member does not sync, the body keeps the last change it wrote. Two of the owner's devices in a repository without a pm can still write the same change twice if their syncs cross within seconds.
- **A GENESIS with the mark waits for NoCentralDB.** Until NOC-902 lets nexus-flow write the mark's node, such a GENESIS is `unsupported` and manufakt.io shows none.
- **Its text is only as trustworthy as its writers.** Every writer of the repository space can edit the body, and one that bypasses nexus-flow with NoCentralDB's SDK can write any text under any commit id, as it could write any ticket or decision. What reaches the base branch still goes through the owner's review.
- **Formatting follows NoCentralDB's rendering.** The body holds what the rendering writes, so manufakt.io shows `-` where the file has `*`, and a block written from the space into the file takes the rendering's form. Blocks nexus-flow does not write keep their bytes.
- **A GENESIS deleted from the base branch keeps its body.** The step reports `missing` and writes nothing, so manufakt.io goes on showing the last body. Deleting GENESIS is a pull request the owner reviews.
- **A team that changes its base branch changes which rules judge a pull request.** The rules are read from whatever `[git] base` names.

## Migration

Nothing to migrate. v1 has no genesis module and stores no product description. A repository that already keeps a `factory/GENESIS.md`, such as this one or nocentraldb, keeps it: `nxs genesis create` and `nxs init` report it as `team` and write nothing. A repository that keeps its product description elsewhere moves it to `factory/GENESIS.md` itself, in a pull request.

To have the merge gate check its rules, such a repository adds the mark before its list of rules on what comes back to the owner, in a pull request the owner reviews. Until it does, the gate reads no rules from it and reserves every pull request for the owner (see "The rules on what comes back to the owner").

GENESIS in the space needs no migration either: a repository space holds none until the first `nxs sync` or `nxs genesis copy` of a version that has the collection writes the first document, and `Engine::genesis` returns `None` until then.

## Open questions

None. The owner answered the questions of the first version on 2026-11-20 (NEX-70, NEX-71), and those of GENESIS in the space on 2026-12-11 (NXS-426); the answers are written into the text above. The one open dependency, NOC-902, which lets nexus-flow write the mark's node, is NoCentralDB's (see "What nexus-flow needs from NoCentralDB").

## Decisions

- **The rules are the list directly after the mark** ("The rules on what comes back to the owner"). Decided by the owner on 2026-11-20 (NEX-77), with RFC 0010 (#171). This narrows "the first list after the mark": only blank lines may stand between the mark and the list's first item. Why: if the list under the mark is deleted, the merge gate must read no rules and send every pull request to the owner, not read some later list in GENESIS as the rules, silently. *Not taken:* the first list anywhere after the mark, which matched this RFC's words most literally.

- **`Engine::genesis_create` takes the repository and opens no database** ("Public surfaces this RFC brings"). Decided by the owner on 2026-11-25 (NEX-232), with RFC 0010. Why: the command opens no NoCentralDB database and touches only files and the local git, so a method on an open `Engine` would need a key store and a member database the command never uses; an associated function with the command's own inputs keeps CLI and library giving the same report, as `Engine::sync_status` does (NEX-102). *Not taken:* a free function outside `Engine`; a method on an open `Engine`, as first written.

- **nexus-flow keeps GENESIS in the repository space as well** ("Which copy is the truth", "GENESIS in the repository space"). Decided by the owner on 2026-12-10 (NXS-426). The file in git stays the truth. Why: the owner wants to see a repository's GENESIS in manufakt.io beside its tickets and decisions, and manufakt.io reads what the seam serves from the space, with no checkout. This replaces "NoCentralDB holds nothing of it for now", which NEX-14 had decided with such a mirror foreseen. *Not taken:* manufakt.io reading `factory/GENESIS.md` from GitHub, which would give it a second source beside the space and a GitHub dependency for one view.

- **GENESIS is rich text in the space, written as changes, and edits made there reach the local file** ("GENESIS in the repository space"). Decided by the owner on 2026-12-11 (NXS-426). `nxs genesis copy` and every `nxs sync` write it; the space's history holds only the changes, never a full copy; an edit in manufakt.io reads as a second person revising at the same time; an edit that arrives through sync is written into the working tree's file, and the sync's output says so. Only pm's member, or the owner's devices where a repository has no pm, writes changes from git into the space; every member's sync writes edits made in the space into its working tree. The file stays the truth: nexus-flow never commits, and an edit reaches the base branch only through a pull request the owner reviews. Why: GENESIS is rich text, a full copy per change wastes the history, and agents must not be surprised by a file that changed under them. *Not taken:* a new string object per version, written only from git and never read back (this RFC's text of 2026-12-10); `nxs genesis copy` alone; a workflow on the base branch; every member writing changes from git, which can insert a change twice.

- **The mark is a node type of nexus-flow's own in the space** ("The mark in the space"). Decided by the owner on 2026-12-11 (NXS-426). The body carries `<!-- nexus-flow: owner-rules -->` as a `nexusFlowOwnerRules` block node, which nexus-flow writes back as that exact line. Why: the rich text holds no HTML comment, and the merge gate reads the list directly after the mark, so the mark must survive a round trip through the space byte for byte. The field's vocabulary declares the node; writing it from Rust waits on NOC-902, and until then a GENESIS with the mark is `unsupported`. *Not taken:* the mark as a paragraph of plain text; NoCentralDB keeping HTML comments; a mark that is not HTML.

## History

- 2026-11-17: published as a draft in #163.
- 2026-11-20: decided by the owner (NEX-70, NEX-71), in #163.
- 2026-11-20: the list of rules narrowed to the one directly after the mark, from RFC 0010 (see "Decisions"), in #173 (NEX-83).
- 2026-11-25: the owner's answer to NEX-232 (`Engine::genesis_create` takes the repository and opens no database) written into the text.
- 2026-12-11: GENESIS kept in the repository space as rich text, written as changes from the base branch and back into the local file, for manufakt.io (see "Decisions"), with `nxs genesis copy` and `Engine::genesis`, in #452 (NXS-426), with the mark as a node type of its own and one writer from git.
