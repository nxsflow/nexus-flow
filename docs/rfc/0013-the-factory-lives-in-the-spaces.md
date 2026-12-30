# RFC 0013: The factory lives in the spaces

Status: Decided (2026-12-23)

This RFC moves everything a repository keeps today in its `factory/` folder into NoCentralDB spaces, and dissolves the folder. That covers the roles, FACTORY, CONFIG, GOALS, GENESIS and the decision log. It follows the owner's decisions of 2026-12-17 and 2026-12-23 on NXS-561, and the goal G2, which is reached only when roles, goals and GENESIS live in the space (NXS-570). For each part it says which space holds it and in which collection. It also says how the factory `nxs` ships becomes one that holds for any repository, and who may change what once CODEOWNERS no longer guards it. It covers what `nxs prime` loads into a session and in which order, the commands, the seam and the browser package's reads and writes, the history and review of a change, and how an existing `factory/` folder moves without stopping the factory that runs on it. Once it is decided, coding tickets can build the factory space, the commands, the new `nxs prime`, the import, and the browser package's part, and this repository and watch-bundestag can switch.

## What it solves

The owner's words set the problem:

- **2026-12-17:** the coordination join belongs in the space, and so does everything else in `factory/`, "because otherwise a browser has no way to edit these files. Whoever does not use nxs has no access to the tickets and decisions anyway, so why to goals and GENESIS?"
- **2026-12-17, on goals:** there are goals of one repository and goals of a coordination. A goal belongs to the coordination when other repositories must contribute to it, and to one repository only when that repository can settle it entirely on its own. A coordination goal names the repository it serves (the consumer) and the repositories likely to contribute, and that list can grow. An agent may move a goal from a repository to the coordination, but never back.
- **2026-12-23:** dissolve `factory/` completely. Roles, FACTORY, CONFIG, goals and GENESIS move into the spaces. The factory `nxs` creates by default must hold for any repository. `nxs prime` brings all of it into the session's context, including the guide to using `nxs`.

Three decided designs stand against this, and this RFC replaces them:

- RFC 0006 keeps the roles, FACTORY, CONFIG and the merge rules as files in git, with the files as the truth (NEX-14).
- RFC 0004 keeps GENESIS as a file with a copy in the repository space (NXS-426).
- CODEOWNERS makes the owner's review the guard against an agent rewriting its own rules (NEX-32; NXS-302 for GOALS).

The decision log already has its home in the repository space (RFC 0003), but this repository still keeps it as files in `factory/decisions/`. The goals already have theirs in the coordination space (RFC 0005), but this repository still keeps them in `factory/GOALS.md`.

What the owner, the agents and manufakt.io need:

- **One home for each part, readable without a checkout.** manufakt.io shows and edits every part from its own copy of the spaces, as it does for tickets (GENESIS.md, "The daily status"; manufakt.io's G3).
- **No agent rewrites its own rules.** This protection has come from the code owners' review. In a space it must come from the members' roles, which NoCentralDB enforces (principle 1).
- **A default factory for any repository.** Nothing of nexus-flow's own way of working may be in it (GENESIS.md, "Every default belongs to the team").
- **One command that loads a session's whole context, within a budget.** That command is `nxs prime`: the guide to `nxs`, the role, the factory, CONFIG, the goals, GENESIS, the work and the rules in force (GENESIS.md, "Decisions and rules").
- **Changes stay as reviewable and traceable as a pull request.** Every change records who proposed it, who accepted it, why, and what changed (principle 4).
- **A switch that does not stop this factory.** pm, the coordinator and the coders read `factory/` today. The coordinator ends with the switch: its duties go to `nxs` (see "The coordinator's duties go to `nxs`").

Out of scope, each covered elsewhere:

- the full text of the shipped defaults, which are default templates the owner decides in their own tickets (GENESIS.md, "What has to come back through me"); this RFC gives their structure only;
- the ticket model (RFC 0002) and the status notes (RFC 0007);
- the merge gate's decision procedure (RFC 0010); this RFC only moves where it reads its rules;
- pairing a further device (G6, RFC 0012).

## The design

### Two kinds of content, two protections

The parts of `factory/` fall into two kinds, and each gets the protection it needs.

- **Rules.** FACTORY, CONFIG, the roles, GENESIS, the daily note's template and the merge gate's rules. They tell an agent how to act and when to ask the owner. An agent must not change them. Today CODEOWNERS enforces that, and branch protection makes it hold whatever an agent's prompt says.
- **Records of the work.** Goals, decisions, tickets and requests. Agents write them by design: an agent records its decisions and proposes goals, and pm moves a goal to the coordination. Where only a person may change something, such as a goal's status or its place in the order, `nxs` refuses an agent (RFC 0005, "Status").

NoCentralDB grants reader, writer and admin per space, never per collection (NoCentralDB RFC 0008). A rule kept in the repository space could therefore be rewritten by every coder, because every coder is a writer there (RFC 0001, "Roles in a space"). A check inside `nxs` binds only `nxs` and the seam. Who signed a change cannot be read until NoCentralDB requirement R6 lands (RFC 0001, "The model"). So the rules get a space of their own, in which no agent is a writer: the **factory space**. The records of the work stay in the spaces they already live in.

*Not taken:*
- Rules in the repository space with a check in `nxs` alone. A writer that uses another client passes the check, so the guard would rest on the agents' prompts, which principle 1 rules out.
- Waiting for per-collection rights in NoCentralDB. No such right is designed there, and G2 is due on 2027-01-03.
- Rules in pm's ad-hoc space, where pm is a reader. The TypeScript SDK cannot open an ad-hoc space yet, so manufakt.io could not show or edit them, and an ad-hoc space is designed for copies handed to a session, not for the truth.

### The factory space

A factory space is a NoCentralDB space of a new kind, `factory`, written into its kind marker when it is created (RFC 0001, "The model"; `SpaceKind` gains `Factory`). It belongs to exactly one other space:

- **The repository's factory space** belongs to a repository space. It holds that repository's FACTORY, CONFIG, roles, GENESIS, daily note template and merge gate rules.
- **The coordination's factory space** belongs to a coordination space. It holds a FACTORY and CONFIG for the group if the owner writes them, and the rules `nxs` reads for the work across the group, such as those of the owner's board (see "The coordinator's duties go to `nxs`"). Nothing else.

The storage crate accepts the collections of this RFC only in a factory space, and refuses them elsewhere with `not_a_factory_space`. It refuses every other module's collection in a factory space with the code the space kind gives (`not_a_repository_space`, `not_a_coordination_space`). The only exceptions are `spaceMember` and the kind marker.

**Finding it.** The space it belongs to holds one record in the frame's collection `spaceFactory`:

| Field | Type | Meaning |
| --- | --- | --- |
| `space` | `nc.string()` | The factory space's id |
| `author` | `nc.string()` | The member id of the device that wrote it: RFC 0001's author stop-gap |
| `createdAt` | `nc.string()` | When it was written, in UTC |

The record is written once, by the device that creates the factory space. It is read as `spaceOrigin` is (RFC 0012, "The repository's origin in the space"): the first object created wins, ties are broken by the smaller object id, and the storage crate refuses it through `Opened::write`. A reader without a checkout, such as manufakt.io, finds a repository's rules from the repository space alone. `nexus-flow.toml` gets no key for it: the space is the truth, and a browser has no file. *Not taken:* `[space] factory` in `nexus-flow.toml`, which a browser could not read and which could disagree with the record.

**Creating it.** Every space of a repository or coordination gets its factory space when the space itself is created:

- `nxs init` creates the repository's factory space right after the repository space, on the same device, and installs the shipped defaults into it (see "Installing the shipped defaults").
- `nxs space create-coordination` does the same for the coordination's factory space, with no defaults installed.
- The browser package does the same when it creates a space (RFC 0012, "When the browser creates the account"; G6, criterion 7).

A space created before this RFC gets its factory space on the first `nxs sync` of a device of the person's account that holds the space as admin, as an existing space received its origin. It costs one space per repository and one per coordination, once, within the person's monthly allowance of spaces (RFC 0001, "Roles in a space").

*Not taken:* one factory space per coordination group, holding every repository's rules. It saves a space per repository. But every developer who may change one repository's CONFIG could then change every repository's, and a repository that leaves the group would have to take its rules out of a space it no longer belongs to. Decided by the owner on 2026-12-23 (see "Decisions").

### Members and roles in the factory space

| Member | Repository's factory space | Coordination's factory space |
| --- | --- | --- |
| The owner's devices | admin | admin |
| Other developers' devices | reader; writer when an admin makes them one | reader; writer when an admin makes them one |
| manufakt.io, as a device of the person's account | the role of the device that pairs it, as in RFC 0001 | the same |
| pm | reader | reader |
| Every other role session (coder, legal, …) | not a member | not a member |
| The merge gate's CI member, `ci` | reader | not a member |
| The migration member | not a member | not a member |

These roles carry the guarantee that no agent rewrites its own rules. NoCentralDB refuses a change by a member without write rights, whatever client it uses. pm is an `agent` and reads its rules without being able to change them. A role session is a `subAgent` of pm and is not a member: pm, as a reader, cannot add members. The session reads copies that pm hands it (see "How a role session reads its rules"). The device that adds pm adds it as a reader of both factory spaces, in the same step in which it adds pm to the repository space and the coordination space (RFC 0001, "Starting pm", step 4). It writes pm's `spaceMember` record there too. A device of the account that pairs later gets its role in the factory spaces as in every other space (NXS-552), since the factory space is a space of nexus-flow's model.

`ci` is a frame role, like `owner` and `app`, and names no role file. It is held by a member of kind `device`, created for the merge gate's workflow by an owner's device with `nxs member add --role ci`, as a reader of the repository's factory space only (see "The merge gate's rules"; decided by the owner on 2026-12-23).

### Where each part goes

| Part today | Goes to | Collection | Who writes it |
| --- | --- | --- | --- |
| `FACTORY.md` | the repository's factory space | `factoryText`, `part: "factory"` | people |
| `CONFIG.md` | the repository's factory space | `factoryText`, `part: "config"` | people |
| `roles/pm.md`, `roles/coder.md`, a team's own roles | the repository's factory space | `factoryRole` | people |
| `roles/coordinator.md` | nowhere: the coordinator ends, and `nxs` takes over its duties | none | none |
| `GENESIS.md` | the repository's factory space | `genesisText` (RFC 0004), moved | people |
| `genesis-guide.md` | not stored: the shipped guide, printed by `nxs genesis guide` | none | none |
| `status-note.md` | the repository's factory space | `factoryText`, `part: "status-note"` | people |
| `merge-gate/gate.toml`, `prompt.md`, `verdict.schema.json` | the repository's factory space | `factoryText`, `part: "merge-gate-rules"`, `"merge-gate-prompt"`, `"merge-gate-schema"` | people |
| `merge-gate/github-workflow.yml` | stays in git, as `.github/workflows/merge-gate.yml`: the forge runs only workflows from the repository | none | the owner, by pull request |
| `GOALS.md`: a goal one repository settles alone | the repository space | `goalsGoal` (RFC 0005), now allowed there | agents propose, people decide |
| `GOALS.md`: a goal other repositories contribute to | the coordination space | `goalsGoal`, with `consumer` and `goalsContributor` | agents propose and move, people decide |
| `decisions/` | the repository space | `decisionsDecision` and its companions (RFC 0003) | every writer, write-once |
| `DECISIONS.md` | not stored: its rules are the decisions module's usage text in `nxs prime`, and `nxs decision --help` | none | none |
| What a factory proposes to change | the repository space, or the coordination space for coordination rules | `factoryProposal` | every writer of that space |
| Each accepted change | the factory space it changes | `factoryChange`, write-once | the person accepting it |

**Nothing of the factory stays in the repository.** After the switch the repository holds no `factory/` folder, no CODEOWNERS line for it and no export. Three things stay, and none is factory:

- `nexus-flow.toml`, which names the spaces;
- the one line in `AGENTS.md` that asks every session to run `nxs prime` (NXS-326), and `@AGENTS.md` in `CLAUDE.md`;
- the forge's own files: the merge gate's workflow, CODEOWNERS for the paths that remain, and the rulesets.

A person who reads the repository on GitHub without `nxs` sees no rules. That follows the owner's reasoning of 2026-12-17: such a person sees no tickets or decisions either. `nxs factory export <dir>` writes every part as Markdown into a directory for a person who wants files on their own machine. `nxs` never reads that directory back. *Not taken:* a generated read-only copy committed to the repository. It would be a second copy that drifts, and the owner asked for nothing to stay (decided by the owner on 2026-12-23).

**The decision log stays in the repository space,** where RFC 0003 put it. A decision is a record of the work, append-only by the storage crate's write-once guard, and agents write it, so it needs no factory space. A decision about a coordination goal is recorded in the repository space of the pm that records it, with the goal as its subject (RFC 0003, "`decisionsSubject`"). *Not taken:* a decision log in the coordination space, which RFC 0003 does not design. No reader needs one yet, and pms already read each other's goals there.

### The factory texts

**`factoryText`** holds one text per part:

| Field | Type | Meaning |
| --- | --- | --- |
| `part` | `nc.oneOf(["factory", "config", "status-note", "merge-gate-rules", "merge-gate-prompt", "merge-gate-schema"])` | Which text |
| `body` | `nc.richText()` | The text, as rich text (NoCentralDB RFC 0013) |
| `version` | `nc.string()` | The version: the first 16 hex digits of the SHA-256 of the body rendered as Markdown with LF line endings |
| `createdAt` | `nc.string()` | When the object was created, in UTC |

One index, `factoryText.byPart` (`part`, `createdAt`, then the object id), finds the text of a part. Should two objects of one part ever exist, the one created first is the text, as for GENESIS (RFC 0004). The merge gate's rules, schema and prompt are text too. `nxs merge-gate rules` parses `merge-gate-rules` as TOML and `merge-gate-schema` as JSON, as it parses the files today (RFC 0010), from the rendering of the body in a fenced code block that holds the whole text.

**`factoryRole`** holds one role:

| Field | Type | Meaning |
| --- | --- | --- |
| `name` | `nc.string()` | The role's name, matching `^[a-z][a-z0-9-]{0,62}$`, and never a frame role (RFC 0006, "The factory's files"; now `owner`, `developer`, `app`, `migration`, `ci`) |
| `body` | `nc.richText()` | The role's instructions, without front matter |
| `prime` | `nc.string()` | The role's `prime` block as YAML, the mapping RFC 0003 defines, extended in "`nxs prime`" below; unset for none |
| `retired` | `nc.boolean()` | Set when the role is retired; a retired role starts no new session |
| `version` | `nc.string()` | As for `factoryText`, computed from `prime` and the body together |
| `createdAt` | `nc.string()` | As above |

One index, `factoryRole.byName`, finds a role. **A role exists when its record exists and is not retired.** `nxs member add --role <role>` for a session refuses a role that the repository's factory space does not hold, with `role_missing`. It reads the factory space from the local copy, so it no longer needs a checkout (it replaces NEX-138's check against the file). The `prime` block moves out of the body into a field of its own. The browser's editor then shows the instructions as rich text and the block as a small form, and `nxs` validates it on every write, so an invalid block is refused when it is written instead of being found when a session starts.

**`genesisText`** moves into the repository's factory space, with its fields, its mark node `nexusFlowOwnerRules` and its index as RFC 0004 designs them. It gains `version`. Its fields `commit`, `committedAt`, `subject`, `base` and `copiedAt` lose their meaning once no file exists, and are no longer written. The `genesisText` object in the repository space stays readable as it is, is never written again, and `Engine::genesis` stops reading it once the factory space holds a GENESIS. `nxs genesis copy` and the GENESIS step of `nxs sync` retire after the switch (see "Migration").

**Rich text everywhere.** Every text is Markdown, and manufakt.io's editor edits it as GENESIS is edited (RFC 0004, "GENESIS in the repository space"). `nxs` writes a change as the smallest edit of the blocks it touches, never as a second full copy (NoCentralDB RFC 0013, "An agent: anchored edits").

### Changing a rule: proposals, acceptance and history

A change to a rule works like a pull request against the factory space: an agent proposes, a person accepts, and the history records both.

**A proposal** is an object in the collection `factoryProposal`. It lives in the space the proposer can write: the repository space for the repository's rules, and the coordination space for the coordination's.

| Field | Type | Meaning |
| --- | --- | --- |
| `key` | `nc.string()` | Its readable id, in the form of a ticket key (RFC 0002), from the proposer's tag |
| `target` | `nc.string()` | What it changes: `factory`, `config`, `status-note`, `merge-gate-rules`, `merge-gate-prompt`, `merge-gate-schema`, `genesis`, `role:<name>` (a new role when none exists), or `retire-role:<name>` |
| `baseVersion` | `nc.string()` | The `version` of the target the proposal was written against; unset for a new role |
| `body` | `nc.string()` | The whole proposed text as Markdown, and for a role the `prime` block as front matter before it |
| `why` | `nc.string()` | Why, in one paragraph |
| `ticket` | `nc.ref()` | The ticket it comes from, if any |
| `status` | `nc.oneOf(["open", "accepted", "declined", "withdrawn"])` | Where it stands |
| `statusAt`, `statusBy`, `statusComment` | `nc.string()` | When, by which member and why the status last changed |
| `createdAt`, `createdBy` | `nc.string()` | RFC 0001's author stop-gap, until R6 |

Every writer of that space may propose, including coders, as every coder may open a pull request that touches `factory/` today. Only the proposer may withdraw an open proposal. A proposal is never deleted.

**Accepting.** A person accepts with `nxs factory accept <proposal>` on a device, or in manufakt.io. Acceptance runs a three-way merge of the proposal's body onto the target as it stands, block by block, with `baseVersion` as the common base, as RFC 0004 merges a change from git into the body. A block changed both by the proposal and since its base is a conflict. `accept` then refuses with `conflict`, names the blocks, and changes nothing, and the proposer writes a new proposal against the current version. Without a conflict, acceptance does three things, in this order:

1. It writes the anchored edits into the target in the factory space.
2. It writes the `factoryChange` record.
3. It sets the proposal's status to `accepted`.

The first two land in the factory space in one transaction. The third lands in the proposal's space, and if it fails, the next `nxs factory proposals` on a person's device finds the `factoryChange` that names the proposal and sets the status then.

**Declining.** `nxs factory decline <proposal> --why <text>` sets `declined` with the reason.

**A person may also edit directly,** with `nxs factory edit <target> --file <path> --why <text>`, or in manufakt.io's editor. Either writes the same `factoryChange`, without a proposal (see "The browser package").

**`factoryChange`** is the history, write-once like a decision (RFC 0003, "Append-only"):

| Field | Type | Meaning |
| --- | --- | --- |
| `target` | `nc.string()` | As on the proposal |
| `previous` | `nc.string()` | The target's `version` before the change; unset for the first text |
| `version` | `nc.string()` | Its `version` after |
| `diff` | `nc.string()` | The unified diff of the Markdown from `previous` to `version`, with three lines of context |
| `why` | `nc.string()` | The reason, the proposal's or the editor's |
| `proposal` | `nc.ref()` | The proposal it accepts, if any |
| `ticket` | `nc.ref()` | The ticket, the proposal's or the editor's, if any |
| `source` | `nc.oneOf(["person", "shipped-default", "import"])` | Whether a person wrote it, `nxs factory install` wrote a shipped default, or `nxs factory import` brought it from a file |
| `by`, `at` | `nc.string()` | The member id of the person's device, and when; RFC 0001's author stop-gap, until R6 |

The storage crate refuses every write to a `factoryChange` after its creation, and refuses a text write in a factory space that does not write a `factoryChange` in the same transaction. The history of a part is then the chain of its changes from `previous` to `version`, and any earlier version can be rebuilt by applying the diffs backwards from the current text. A gap in the chain, such as an edit by a client that writes no record, shows as a change whose `previous` is not the version before it. `nxs factory history` reports it as `gap: true`. *Not taken:* relying on the rich-text field's own history alone. It records each keystroke without a reason or a proposal, and NoCentralDB offers no reading of who made a change until R6.

**Who may do what with `nxs`.** NoCentralDB's rights decide what a member can write at all. On top of that, `nxs` and the seam check the member's kind and role:

| Action | Owner's device | Another person's device, writer | Another person's device, reader | pm | Role session |
| --- | --- | --- | --- | --- | --- |
| Read every rule | yes | yes | yes | yes | its role's copies only |
| Propose a change | yes | yes | yes | yes | yes |
| Accept or decline a proposal, edit directly | yes | yes | refused by NoCentralDB | refused: `factory_change_needs_a_person` | refused: `factory_change_needs_a_person` |
| Install or update the shipped defaults | yes | yes | refused by NoCentralDB | refused | refused |
| Copy rules into a role's ad-hoc space | yes | yes | no | yes | no |
| Add a proposed goal, move a goal to the coordination | yes | yes | yes | yes | add only, in its repository space |
| Set a goal's status or order, edit a goal that is not `proposed` | yes | yes | yes | refused: `goal_change_needs_a_person` | refused: `goal_change_needs_a_person` |
| Record a decision | yes | yes | yes | yes | yes |

For the rules, `factory_change_needs_a_person` duplicates what NoCentralDB already enforces. It gives a clear error before the write, instead of the space's refusal. For goals, the `nxs` check is the only guard until R6. It binds `nxs` and the seam, and once R6 lands, readers can ignore a status or rank that an agent signed (see "Goals" and "What it does not do").

### How a role session reads its rules

A role session is not a member of the factory space. pm cannot add one, and making each session a member would mean one more membership to add and remove per session. So the session reads its rules as copies, the way it reads the requests its tickets name (RFC 0009, "Members and roles"). pm keeps the copies in the ad-hoc space of the session's role, where pm is admin and the session is a reader (RFC 0001, "Roles in a space").

**`factoryCopy`**, in an ad-hoc space only:

| Field | Type | Meaning |
| --- | --- | --- |
| `target` | `nc.string()` | `factory`, `config`, `genesis` or `role:<name>`, the session's own role |
| `source` | `nc.string()` | The factory space's id |
| `version` | `nc.string()` | The `version` of the text it copies |
| `body` | `nc.string()` | The text as Markdown, and for a role, the `prime` block as front matter |
| `copiedAt` | `nc.string()` | When pm wrote it |

pm writes the four copies when it creates a role's ad-hoc space. Whenever its watch sees a new version of a copied text, it writes a new copy (`nxs factory copies --refresh`, which every pm tick runs). A copy is an object of its own per version, and readers take the newest by `copiedAt`. A session that asks `nxs factory show genesis` reads the copy. The merge gate's rules and the daily note template are not copied, since only pm and the gate read them.

**The limit this leaves.** pm writes the copies, so a pm could hand its sessions altered rules. That is the trust a session already gives pm, which writes its ticket and chooses its work. No agent can change the rules it is itself bound by: pm reads its own from the factory space. A person's device is admin of every ad-hoc space (NXS-464) and can check that the copies match: `nxs factory copies --check` compares every copy's body with the factory space's text at the copy's version and lists each difference. *Not taken:* each session as a reader of the factory space, added by a device. A device is not always running when pm starts a session, and the session would read the rules of every role (decided by the owner on 2026-12-23).

### Goals

Goals stay records of the work, in the spaces RFC 0005 designs, with the owner's rule of 2026-12-17 added.

**A repository's goals live in its repository space.** The storage crate now accepts `goalsGoal` in a repository space as well as in a coordination space. A repository therefore needs no coordination space of its own to use goals. This replaces RFC 0005's rule that a repository in no group creates one (NEX-62). Keys and numbering are as in RFC 0005, per space.

**A coordination goal names its consumer and its contributors.** In a coordination space, `goalsGoal` gains one field:

| Field | Type | Meaning |
| --- | --- | --- |
| `consumer` | `nc.ref()` | The `requestsRepository` record of the repository the goal serves (RFC 0009, "Repositories in the space") |

The contributors are objects of their own, because NoCentralDB has no field of many references (RFC 0005, "No ticket list on the goal"). **`goalsContributor`**, in the coordination space: `goal` (`nc.ref()` to the goal), `repository` (`nc.ref()` to a `requestsRepository` record), `addedAt` and `addedBy`. A contributor is added and never removed, since the list only grows as the work shows who must contribute. `nxs goal add --coordination` requires `--consumer <repository>`, and takes `--contributor <repository>` once per likely contributor. `nxs goal contributor add <goal> <repository>` adds one later. pm and people may add contributors.

**Moving a goal to the coordination.** `nxs goal move <goal> --consumer <repository> [--contributor <repository> …]`, run in a checkout of the repository whose goal it is, does three things:

1. It creates the goal in the coordination space with the same title, description, `reachedWhen`, status and rank, and the field `movedFrom`, a reference to the repository goal.
2. It sets the repository goal's status to `moved`, a new status, with the field `movedTo`, a reference to the coordination goal.
3. It leaves every ticket that serves the old goal as it is.

A reader follows `movedTo` when it resolves a ticket's goal (RFC 0005, "A ticket serves a goal"), so no ticket needs rewriting. Any member that may add a goal may move one, agents included, since a move does not change what is in focus. The coordination goal arrives in focus only if the repository goal was in focus, and keeps its order there among the coordination's goals by its rank. A person may reorder it afterwards. **There is no move back.** `nxs` offers no command that moves a coordination goal to a repository, and refuses a write that sets `movedTo` on a coordination goal or `movedFrom` on a repository goal, with `goal_move_is_one_way`. A coordination goal that turns out to need only one repository stays in the coordination, with that repository as its only contributor.

**Who changes a goal.** RFC 0005's rule holds in both kinds of space: only a person sets a status other than `proposed` and moves a goal in the order. This RFC adds that only a person edits the title, description or `reachedWhen` of a goal that is not `proposed`. A goal is what pm reports against, and the owner set it (NXS-302). *Not taken:* goals in the factory space, where NoCentralDB would enforce the rule. pms add proposed goals and move goals, which the owner wants, and the factory space has no agent writer (decided by the owner on 2026-12-23).

**A coder's goals.** A role session is a writer of its repository space, so it reads the repository's goals. It still sees a coordination goal only as the reference on its ticket (NEX-38).

### The coordination join lives in the spaces

NXS-560 needs the browser to join a repository's space to a coordination. The CLI records the join in `nexus-flow.toml` today, and in the coordination space's `requestsRepository` record (RFC 0009). The join gets a record in the repository space too, so both sides of it live in the spaces.

**`spaceCoordination`**, in the repository space: `space` (the coordination space's id), `left` (`nc.boolean()`), `author` and `at`. `nxs space join-coordination` and the browser package's `joinCoordination` write it together with the `requestsRepository` record, and `leave-coordination` sets `left` on both. The repository's coordination is the newest record whose `left` is unset, ordered by `at`, then by object id. **The space is the truth.** `nexus-flow.toml`'s `[space] coordination` becomes a cache that `nxs sync` rewrites from the record, and a checkout whose file and record disagree follows the record and reports `coordination_file_stale` on its next sync. Following the record, and rewriting the file from it, is a later step. Until then a session whose checkout's file names no coordination uses the one coordination space its own database holds, which it holds because an admin of that coordination added it, at pairing or with `nxs member add`. A session that holds two or more is refused with their ids and asked to name one under `[space]`; one that holds none is refused as before. A file that names a coordination is followed as it is, and a device without the line is unchanged. RFC 0009's rule that a repository belongs to at most one coordination still holds, since `nxs` refuses a second join. *Not taken:* the coordination side alone, which a reader that holds only the repository space, such as a coder, could not see.

### The default factory holds for any repository

The defaults `nxs` installs are the least a factory needs to run, and nothing of nexus-flow's own way of working (NXS-140). Today's shipped texts mostly hold that line already. This repository's own factory does not. The table lists what in `factory/` is specific to nexus-flow, and where it goes: always into this repository's own factory space, never into the shipped default.

| Specific to nexus-flow today | Where it is | Goes to | The default says instead |
| --- | --- | --- | --- |
| Linear, workspace and team, the GraphQL API behind the environment's proxy, `NXS-<n>` ids, the move from `NEX` | CONFIG, coder and pm roles, AGENTS.md | this space's CONFIG, until G2 moves tickets onto `nxs ticket` | tickets are `nxs ticket` in the repository space |
| The owner's name and forge login, the agent account and its email | CONFIG | this space's CONFIG | *to fill in*; the owner is the person whose devices are admins |
| Claude Code cloud sessions, the environment's name, its setup script, the toolchain version, the skip-worktree cloud block in AGENTS.md | CONFIG, FACTORY "Running it", coder role, AGENTS.md | this space's CONFIG, under "Agent framework"; the cloud block disappears with the switch | *to fill in*: the agent framework and how pm starts, messages and ends a session |
| The merge trains, stacks through the forge's API, the labels `ci`, `macos` and `skip-changes`, "Merge stack" and the other exceptions, the owner's working windows in Europe/Berlin | CONFIG "Merge rule", pm role | this space's CONFIG and pm role, in the team's sections | the merge gate (RFC 0010) with its minimal rules; every PR opens as a draft |
| The paths in `.github/CODEOWNERS` that guard `factory/` | CODEOWNERS, CONFIG | gone: the factory space's roles guard the rules; CODEOWNERS keeps the forge's own paths | nothing about CODEOWNERS and the factory; the default names CODEOWNERS only for the team's code |
| The release ring: alphas from `main`, betas and stables from `release/X.Y`, `release.yml`, notes PRs, `cargo xtask promotion-check` | CONFIG "Releases", pm role | this space's CONFIG and pm role | no release process; a team adds one |
| Cargo, the crate names, `cargo xtask commit-roles`, `changes check`, `decisions`, `rfc-index`, change fragments under `changes/` | CONFIG "Gate command", coder role | this space's CONFIG | *to fill in*: the gate command |
| RFCs in `docs/rfc/`, decided by the owner | CONFIG "Designs", roles | this space's CONFIG | no design process; a team adds one |
| The `Role:` and `Claude-Session:` commit trailers and the check that enforces them | FACTORY, coder role | this space's FACTORY | commits name the ticket; a team may add a trailer rule |
| The daily note: Claude Docs, German, 06:00 Europe/Berlin, the sections Ziele, Wie automatisch die Kette lief, Was ein Entwickler jetzt kann | FACTORY, CONFIG, pm role | this space's status-note template and CONFIG | the status note of RFC 0007, by `nxs status`, at 06:00 in the coordination's time zone |
| The coordinator, the owner's queue and merge cards in German | `roles/coordinator.md`, FACTORY, CONFIG, pm role | gone: the coordinator ends, `nxs` takes over its duties (see "The coordinator's duties go to `nxs`"); the values it applies, such as the owner's working windows, go to this space's CONFIG or to the board's rules | the board's defaults, once the follow-up designs them |
| manufakt.io's stages and relays | GOALS, pm role | this space's CONFIG | the relay `nxs sync` chose |
| Lanes 2 and expedite 1, chosen for a usage limit | CONFIG | this space's CONFIG | lanes 2, expedite 1, as values to change |
| `cargo xtask decisions` and `factory/decisions/` | DECISIONS.md, every role | gone: `nxs decision` | `nxs decision` and `nxs prime` |
| The goals G1 to G7 | GOALS.md | this repository's and this coordination's goals | no goals |
| nexus-flow's product | GENESIS.md | this space's GENESIS | the GENESIS template |

**The shipped defaults' structure.** These are the texts' outlines, not the texts. Each text is a default template the owner decides in its own ticket.

- **FACTORY**: what the factory is (owner, tickets, pm, role sessions); the life of a ticket from intent to merge; how goals set the order; what pm does and never does; rules for every role session; what goes to the owner and how a question is asked (a ticket of type `question`); the merge gate; decisions; how the owner hears back (the status note); how the factory runs, framework-neutral; how a rule changes (propose, a person accepts). Every step names its `nxs` command.
- **CONFIG**: one table, each line a setting with a default or *to fill in*: owner, tickets, decisions, questions to the owner, lanes, when a lane is free, expedite lanes, base branch (pointing at `nexus-flow.toml`), branch per ticket, gate command, merge rule, agent framework, agent account on the forge, status note time, language. Below it, an empty section "This team's own rules" for what a team adds, such as a release process.
- **Role `pm`**, with `prime: {factory: full, config: full, genesis: full, goals: full, tickets: next}`: before anything else; on start; on every tick; starting a role session, including writing the copies; reviewing; the merge gate; the status note; proposing a change to a rule; never.
- **Role `coder`**, with `prime: {factory: full, config: full, genesis: outline, goals: outline, tickets: own}`: before anything else; doing the ticket, test first; until the pull request is merged; proposing a change to a rule; never.
- **status-note**: RFC 0007's template.
- **merge-gate-rules, -prompt, -schema**: RFC 0010's minimal set. The workflow is written into `.github/workflows/` by `nxs factory install` as a file, since the forge runs only files. It is the one file install still writes.
- **GENESIS**: the template of NXS-135. The guide is printed by `nxs genesis guide` and never stored.

The test that holds today's shipped texts free of this repository's names (NXS-140) covers every shipped part, and checks that no shipped text names a path under `factory/`, which NXS-544 found in the coder role.

### Installing the shipped defaults

`nxs factory install [--update]` keeps RFC 0006's states and its list of shipped hashes (`templates/factory/shipped.toml`). It now compares each shipped text with the text of the same part in the repository's factory space instead of a file:

| The space's text | State | What `install` does |
| --- | --- | --- |
| Missing | `written` | Writes the current default, with a `factoryChange` of source `shipped-default` |
| Identical to the current default | `current` | Nothing |
| Identical to an earlier default | `older_default` | Nothing; with `--update`, writes the current default and reports `updated` |
| Anything else | `team` | Nothing |
| Present, and its part is retired | `retired` | Nothing |

"Identical" compares the body rendered as Markdown, with LF line endings, and for a role the `prime` block written as front matter before it, in the form the shipped file has. The report's `files` become `parts`, each with `part` and `state`. `codeowners` leaves the report, since no rule lives in a path CODEOWNERS could cover. The merge gate's workflow keeps RFC 0006's file states under a key `files`, for that one file.

Install now writes into a space, so it opens the device's database and runs only on a person's device. It refuses a session with `factory_change_needs_a_person`. `Engine::factory_install` becomes a method on an opened `Engine` and stops being an associated function. This replaces NXS-300's choice: there is no space to write without a key store. `nxs init` runs it as its last step, as before, after it has created the factory space.

### `nxs prime`

`nxs prime` loads everything a session needs into its context: the guide to using `nxs`, its role, the factory, CONFIG, GENESIS, the goals, its work and the rules in force. It reads the local copy only and does not sync (RFC 0001, "Reading and writing").

**The parts, always in this order:**

| # | Part | Source | pm | coder |
| --- | --- | --- | --- | --- |
| 1 | Using nxs | compiled into `nxs` | full | full |
| 2 | Role | the role record, then the role's body | full | full |
| 3 | Factory | `factoryText` `factory` | full | full |
| 4 | Config | `factoryText` `config` | full | full |
| 5 | Genesis | `genesisText` | full | outline |
| 6 | Goals | goals in the repository space, then the coordination's | full | outline, the repository's only |
| 7 | Tickets | the repository space | next | own |
| 8 | Decisions in force | the repository space | index, filtered by topics | index, filtered by topics |

The order goes from how to act to what to act on. The guide and the role come first, so a session that reads only the start knows how to use `nxs` and who it is. The factory and CONFIG follow, because they bind every step. GENESIS and the goals say what the work moves towards. The tickets say what to do now. The decisions come last, being the longest part and the one a session looks things up in. This extends RFC 0003's order (usage, role, genesis, goals, tickets, decisions) with the factory and CONFIG after the role.

**Where pm and a coder read.** pm reads parts 3 to 5 from the repository's factory space, where it is a reader. A role session reads them from the copies in its role's ad-hoc space, and its role from the copy `role:<name>`. Its role record still comes from its own record there (RFC 0003, "The role"). A device, which has no role, gets parts 1, 6 and 8, as today.

**Modes.** The role's `prime` block gains the keys `factory` and `config`, and `outline` as a mode for every text part:

- `full` prints the text as it is.
- `outline` prints the text's headings, levels 1 to 3, each with the first sentence of the paragraph under it, and a last line naming the command that prints it in full. Nothing in an outline is chosen by a model: the same text always gives the same outline.
- `pointer` prints only that command.
- `none` prints nothing.

The defaults when a key is missing are `full` for `factory`, `config` and `genesis`, and `outline` for `goals`. A block without `prime` therefore prints every rule a session must follow. The goals part in `full` prints every goal in focus with its description and `reachedWhen`, and every other goal as one line. In `outline` it prints the goals in focus as one line each.

**The guide to using nxs** is part 1, printed in full always. It is a short fixed text per module, compiled into the binary, owned by each module's RFC under "In `nxs prime`" (RFC 0003, "`nxs prime`"). This RFC adds one module, `factory`, after `nxs` and before `goals`. Its text is under "In `nxs prime`" below. The frame's text (RFC 0001) gains one line on how a session changes a rule. Together they are the guide the owner asked for. It is printed the same for every member and before the first sync, so a session that has nothing else still learns how to get it.

**The budget.** A session reads `nxs prime` at its start and after every compaction, so its size is paid many times. This repository's factory as files is about 72 KB without the decisions, and the index of its decisions in force is longer still. `nxs prime` therefore prints within a budget: by default 64 KiB of output, counted in bytes of the Markdown rendering, set per role with the `prime` block's key `budget` (a whole number of KiB from 16 to 512). When the parts in their modes exceed it, `nxs prime` lowers them one step at a time, in this order, until the output fits or nothing more can be lowered:

1. The decisions index is cut to the decisions with the topic `all` and the role's topics. Without topics, it is cut to the newest decisions that fit, with a line naming how many are left out and the command that lists them.
2. Goals from `full` to `outline`.
3. GENESIS from `full` to `outline`, then to `pointer`.
4. The tickets part to its first three items.

The guide, the role, FACTORY and CONFIG are never lowered: they are the rules a session must follow. If they alone exceed the budget, `nxs prime` prints them anyway and reports it. Every step taken is listed in the output, so a session knows what it did not get and how to fetch it. *Not taken:* a summary written by a model, which would differ between runs and could drop a rule; truncation at a byte count, which cuts a rule in half.

**Fetched on demand.** Everything not printed in full is one command away: `nxs factory show <part>`, `nxs genesis show`, `nxs goal show <goal>`, `nxs ticket show <key>` and `nxs decision show <handle>`. The outline's last line and the budget report name the right one.

**The JSON** keeps RFC 0003's keys and adds `factory` and `config`, each `{mode, version, text | outline}`. `genesis` and `goals` lose `path` and `source: "goals_md"` and gain `version` and `outline`. A top-level `budget` is `{limit, used, lowered: [{part, from, to}]}`. `role_file` becomes `role_source`: `factory_space` or `ad_hoc_copy`, with the role's `version`. An invalid `prime` block can no longer be stored (see "The factory texts"). A role that is missing gives `role_error` `{code: "role_missing"}` and the defaults, as `role_file_error` does today.

**Until the switch** (see "Migration"), a repository whose factory space holds no FACTORY reads the files as today, and reports `source: "files"` per part. This is how pm and the coders can use the new `nxs prime` before the rules move.

### Commands and the seam

**Commands.** All of them print JSON by default and Markdown with `--md`.

| Command | What it does | Who |
| --- | --- | --- |
| `nxs factory list` | Every part, with its version, its last change and whether a proposal is open for it | every reader |
| `nxs factory show <target> [--at <version>]` | One text, or an earlier version rebuilt from the history | every reader; a role session reads its copies |
| `nxs factory history <target>` | The `factoryChange` records of a part, newest first, with `gap` | every reader |
| `nxs factory propose <target> --file <path> --why <text> [--ticket <key>]` | Writes a proposal | every writer of the repository or coordination space |
| `nxs factory proposals [--status <status>]`, `nxs factory proposal <key>` | Lists the proposals, or shows one with its diff against the current text | every reader |
| `nxs factory accept <proposal>`, `nxs factory decline <proposal> --why <text>`, `nxs factory withdraw <proposal>` | As in "Changing a rule"; `withdraw` by the proposer only | a person; the proposer |
| `nxs factory edit <target> --file <path> --why <text> [--ticket <key>]` | A direct change by a person | a person |
| `nxs factory install [--update]` | As in "Installing the shipped defaults" | a person |
| `nxs factory import [--base <ref>] [--check] [--skip <path> …]` | Reads `factory/` from the base branch into the spaces (see "Migration") | an owner's device |
| `nxs factory export <dir>` | Writes every part as Markdown into a directory, never read back | every reader |
| `nxs factory copies [--refresh \| --check]` | Lists the copies in the role spaces, writes new ones, or compares them with the source | pm; a person for `--check` |
| `nxs genesis create`, `nxs genesis show`, `nxs genesis guide` | Creates GENESIS from the template in the factory space; prints it; prints the shipped guide | a person; every reader; anyone |
| `nxs goal add --coordination --consumer <r> [--contributor <r> …]`, `nxs goal move <goal> --consumer <r> [--contributor <r> …]`, `nxs goal contributor add <goal> <r>` | As in "Goals" | as in "Goals" |

`--file -` reads standard input. A `target` is written as in the proposal's `target` field.

**The seam.** These methods are on an opened `Engine`, each the counterpart of its command (the decision on CLI and library parity stays in force):

- `factory_parts()`, `factory_part(target, at)`, `factory_history(target)`;
- `factory_propose(target, markdown, why, ticket)`, `factory_proposals(status)`, `factory_proposal(key)`;
- `factory_accept(key)`, `factory_decline(key, why)`, `factory_withdraw(key)`, `factory_edit(target, markdown, why, ticket)`;
- `factory_install(update)`, `factory_import(base, check)`, `factory_copies(mode)`;
- `genesis()`, now read from the factory space;
- `goal_move(goal, consumer, contributors)`, `goal_contributor_add(goal, repository)`.

Every read takes the space from the open engine's repository space and its `spaceFactory` record, so a browser engine, which has no `nexus-flow.toml`, reads the same as `nxs`.

### The browser package

The browser package gets the reads and writes manufakt.io needs to show and edit every part. `spaceId` is always the repository or coordination space the person opened. The package finds the factory space through `spaceFactory`, so a page never addresses a factory space itself. `spaces()` lists factory spaces with `kind: "factory"`, so manufakt.io can tell them apart, and does not show them as boards. Every write runs the same storage-crate checks as `nxs`, from the same Rust. The package refuses nothing that NoCentralDB allows a device, since manufakt.io is a person's device. The owner's board that replaces the coordinator, and its entries in the browser, are NXS-610's (see "The coordinator's duties go to `nxs`").

**Reads.** Each returns a promise, and reads the local copy only.

| Export | Answers |
| --- | --- |
| `factoryParts(spaceId)` | `FactoryPart[]` without `markdown`: every text, GENESIS and every role of the space's factory space, retired roles included, ordered `factory`, `config`, `genesis`, `status-note`, the merge gate's parts, then the roles by name. Empty while the database holds no factory space for it. |
| `factoryPart(spaceId, target, at?)` | `FactoryPart` with `markdown`, or `null` when the space holds no such part. `target` is any proposal target: `"factory"`, `"config"`, `"genesis"`, `"role:<name>"` and so on, so GENESIS and the roles are read here too. With `at`, the text at that version, rebuilt from the history, or `null` when no change in the chain reaches it. |
| `factoryHistory(spaceId, target)` | `FactoryChange[]`, newest first |
| `factoryProposals(spaceId, status?)` | `FactoryProposal[]` without `markdown` and `diff`, newest first |
| `factoryProposal(spaceId, key)` | `FactoryProposal` with `markdown` and `diff` against the current text, or `null` |
| `goals(spaceId)` | `Goal[]` of that space, repository or coordination: the goals in focus in their order, then the others by status and `statusAt`, as `nxs goal list` |
| `goal(spaceId, key)` | `Goal`, or `null` |
| `decisions(spaceId, filter?)` | `DecisionItem[]`, the index as `nxs decision list`, with `decidedBy` and `why` (NXS-680); `filter` is `{ current?, ticket?, topic?, since? }` |
| `decision(spaceId, handle)` | `Decision`, one decision in full, or `null` |

```ts
interface FactoryPart {
  /** As a proposal names it: "factory", "config", "genesis", "role:pm", … */
  target: string;
  /** "text", "genesis" or "role". */
  kind: "text" | "genesis" | "role";
  /** The role's name, for a role; null otherwise. */
  name: string | null;
  /** For a role: whether it is retired. Always false for a text. */
  retired: boolean;
  /** The version, as `factoryChange.version`. */
  version: string;
  /** The text as Markdown, a role with its `prime` block as front matter. Left out by `factoryParts`. */
  markdown?: string;
  /** The newest change: when, by whom and why; null for a text no change record names. */
  lastChange: { at: string; by: Person; why: string; source: "person" | "shipped-default" | "import" } | null;
  /** The keys of the open proposals for this part, oldest first. */
  openProposals: string[];
  /** The `nxs factory install` state, from the shipped hashes. */
  installState: "current" | "older_default" | "team" | "retired";
}

interface FactoryChange {
  target: string;
  previous: string | null;
  version: string;
  /** The unified diff, as stored. */
  diff: string;
  why: string;
  source: "person" | "shipped-default" | "import";
  /** The proposal's key, the ticket's key; null when none. */
  proposal: string | null;
  ticket: string | null;
  by: Person;
  at: string;
  /** true when `previous` is not the version before it in the chain. */
  gap: boolean;
}

interface FactoryProposal {
  key: string;
  target: string;
  baseVersion: string | null;
  /** Whether the target moved on since `baseVersion`, so accepting may conflict. */
  stale: boolean;
  why: string;
  ticket: string | null;
  status: "open" | "accepted" | "declined" | "withdrawn";
  statusAt: string | null;
  statusBy: Person | null;
  statusComment: string | null;
  createdAt: string;
  createdBy: Person;
  /** Left out by `factoryProposals`. */
  markdown?: string;
  diff?: string;
}

interface Goal {
  key: string;
  title: string;
  description: string | null;
  reachedWhen: string | null;
  status: "proposed" | "focus" | "later" | "reached" | "dropped" | "moved";
  /** Its place among the goals in focus, 1 first; null out of focus. Not the stored rank string. */
  position: number | null;
  statusAt: string | null;
  statusBy: Person | null;
  statusComment: string | null;
  owner: Person | null;
  /** In a coordination space: the repository it serves, by its record's name; null in a repository space. */
  consumer: string | null;
  /** In a coordination space: the contributing repositories, by name, in the order they were added. */
  contributors: string[];
  /** Where a moved goal went, resolved: the coordination goal's key and title; null unless `moved`. */
  movedTo: { key: string; title: string } | null;
  /** Where it came from: the repository's name and the repository goal's key; null unless moved here. */
  movedFrom: { repository: string; key: string } | null;
  conflict: boolean;
}
```

`Person` is the board's (`TicketItem.assignee`): a member's tag and role, never a member id or an account fingerprint. `DecisionItem` and `Decision` carry the fields of `nxs decision list` and `nxs decision show` (RFC 0003, "Reading decisions"), in camel case. `movedTo` is always resolved: the package follows it in the coordination space, which manufakt.io holds as a person's device. A goal whose target its database does not hold gives `{ key: null, title: null }`, typed as such.

**A ticket shows the goal it serves, moved goals resolved.** `TicketItem` gains `goals: GoalLink[]`, each `{ key, title, status, space: "repository" | "coordination" }`. A link to a `moved` goal is followed through `movedTo`, so the ticket shows the coordination goal, and `movedFrom` on the link names the repository goal it came through. A goal the database does not hold reads `{ key: null, title: null, status: "unknown", space }`. The ticket's stored reference is never rewritten.

**Changes, without polling.** `onChange(listener)` calls `listener(spaceId, changed)` after each sync, once per space whose data changed. `changed` lists what changed, any of `"tickets"`, `"goals"`, `"decisions"`, `"factory"` and `"proposals"`. A change in a factory space is reported under the repository or coordination space it belongs to, as `"factory"`. The second argument is new. A listener that takes only `spaceId` keeps working, but is now also called for a change that touched no ticket, which it can ignore by reading `changed`. A page re-reads what `changed` names. No export needs to be polled.

**Writes.**

| Export | Does |
| --- | --- |
| `factoryAccept(spaceId, key)`, `factoryDecline(spaceId, key, why)` | As `nxs factory accept` and `decline`; reject with `conflict` and the blocks, as the command does |
| `factoryEdit(spaceId, target, markdown, why)` | A direct change by a person: the whole new Markdown, written as anchored edits with its `factoryChange`, so an editor that saves on demand needs nothing else |
| `factoryInstall(spaceId)` | As `nxs factory install`, for a space the browser created (G6, criterion 7); answers its report |
| `goalAdd`, `goalStatus`, `goalEdit`, `goalMove`, `goalContributorAdd` | As the `nxs goal` commands, answering the `Goal` |
| `createCoordination`, `joinCoordination` | NXS-560 |

**The order of delivery.** manufakt.io shows before it edits, so the package ships in four steps, each in a browser alpha of its own:

1. **Reads.** Every read above, `TicketItem.goals`, `onChange`'s `changed`, and `kind: "factory"` in `spaces()`. This is the first browser alpha after the factory space is built, and it is enough for manufakt.io to show every part of G2.
2. **Decisions by the person.** `factoryAccept`, `factoryDecline` and the goal writes: the owner accepts proposals and sets the focus in manufakt.io. `factoryInstall` ships here too, or earlier with G6's criterion 7 if that needs it first. `createCoordination` and `joinCoordination` follow NXS-560's own order.
3. **Editing on save.** `factoryEdit`: a page edits a text in its own editor and saves the whole Markdown.
4. **The live editor.** A rich-text binding for a factory text, as RFC 0004 has for GENESIS, with the call that records a finished edit. It needs a handle on the factory text's rich-text field that NoCentralDB's editor binding can attach to, across the wasm package's database, which neither the package nor NoCentralDB offers today. Its design is NXS-611. Until it lands, step 3 is how a person edits in manufakt.io, and every edit writes its change record in the same transaction.

### The merge gate's rules

The merge gate (RFC 0010) reads the rules from the commit the base branch points at today, so a pull request cannot loosen the rules that judge it. After the switch, the rules are not in any commit. They are in the factory space, and a pull request cannot touch them at all. The gate's decide step reads them through the CI member `ci`, a reader of the repository's factory space. Its key is a secret of the workflow: it can read the rules and nothing else, and it writes nothing. `nxs merge-gate rules` and `decide` take `--factory-space` instead of `--base` for the rules. They record the `version` of each text they read in their report, where `base` recorded the commit. CODEOWNERS and the changed paths are still read from the base commit, since they are the forge's. *Not taken:* keeping the rules in git under `.github/merge-gate/`. That needs no key in CI, but it leaves part of the factory in the repository, which the owner ruled out on 2026-12-23 (decided by the owner on 2026-12-23, see "Decisions").

### The coordinator's duties go to `nxs`

The coordinator ends (decided by the owner on 2026-12-23: "den Koordinator wird es nicht mehr geben, weil er durch nxs deterministisch umgesetzt wird"). There is no coordinator role in any factory space, no member and no shipped text for it. What it did by judgement today, `nxs` does by rule. These are its duties, from `factory/roles/coordinator.md`, FACTORY, CONFIG and pm's role:

- **The owner's board.** One view of everything that waits for the owner: decision cards (needs-owner questions) and merge cards (a PR or a stack's top with its head), ranked by the goal each serves, in the goals' order (NXS-495), and timed to the owner's working windows.
- **One Rust PR at a time on the merge lane.** Of the merge cards that touch code, only one is on the board at a time, so two cards never conflict.
- **The expedite lane.** A change to the goals or to the factory's rules jumps the merge lane.
- **A card is checked before it is shown.** The head pm named is the PR's head, it has no conflict with the base branch or with another card, and CI is green on that head (on the top head, for a stack). A card that fails a check is not shown, and pm is told why.
- **A card is pulled when a new run starts.** A push or a new CI run on a card's PR takes the card off the board until the checks pass again on the new head.
- **Closing the loop.** When the owner merges or answers, the card goes, and pm learns of it from the record, not from a message.

**This RFC does not design that mechanism.** A follow-up RFC does, under G2: the board's records, the commands, how `nxs` learns the forge's state without the network on the read path (GENESIS.md, principle 3; the merge gate's way of taking the forge's state as input, RFC 0010, is the model), and manufakt.io's view of the board. This RFC assumes three things of it:

- **Its rules live in the factory spaces, in a part `nxs` reads.** The lanes (one code PR at a time, which paths are code, which changes take the expedite lane) and the owner's working windows are values a command must apply the same way every time, so they are not prose in CONFIG. RFC 0006 keeps CONFIG free of values a script reads, and this RFC keeps that rule. The follow-up adds a machine-read part to `factoryText`, as `merge-gate-rules` is: the repository's in the repository's factory space, and the group's board, which ranks cards across repositories by the coordination's goals, in the coordination's factory space. Only people write it, like every rule. CONFIG names the part in a line, for people.
- **pm writes cards and never shows or hides them.** pm proposes a card, and `nxs` decides by rule whether it is on the board. No agent can then reorder the owner's queue.
- **Until it lands, nothing breaks.** The coordinator's session keeps running from its own session instructions, which `nxs factory export` gives it once before the switch, and pm keeps sending it cards. The switch imports no coordinator role. When the follow-up's board runs, the coordinator's session is ended.

### What nexus-flow needs from NoCentralDB

Nothing new to build this RFC. The space kind is nexus-flow's own marker, rights per space and rich text exist, and the browser package already opens and syncs spaces through the Rust SDK compiled to wasm. Three things bear on it:

- **R6, who signed a change** (RFC 0001), turns the author fields of `factoryChange`, `factoryProposal` and goals into signatures that readers check. It also lets a reader ignore a goal status that an agent signed. This RFC does not wait for it.
- **The person's monthly allowance of spaces.** The factory spaces cost one per repository and one per coordination, once.
- **Ad-hoc spaces from the TypeScript SDK.** They are not needed. manufakt.io reads the factory space, never the copies.

### What depends on RFC 0012 and G6

- **The origin.** The factory space is found from the repository space through `spaceFactory`, not by origin. A board in manufakt.io that RFC 0012 names `<org>/<repo>` shows that space's rules.
- **A second copy that merges** (RFC 0012, "When a second copy of the project merges"). The copy's factory space merges with the repository. For each part whose text in the copy is neither a shipped default nor the account space's text, the merge writes a `factoryProposal` into the account's repository space, so a person decides. Then the copy's factory space is left, as the copy's repository space is.
- **A further device** gets its role in the factory spaces as in every space of the account (NXS-552).
- **A cloud session that starts a project** (G6, criterion 7). The browser through which the person accepts creates the repository space, so it creates the factory space and installs the defaults too, through the browser package's `factoryInstall(spaceId)`.

**Buildable before G6's pairing work lands:**

- the space kind, the collections and their guards;
- `spaceFactory` and `spaceCoordination`;
- every command and seam method on one device;
- `nxs prime` with the file fallback;
- `nxs factory import`, `export` and `copies`;
- repository goals and moves;
- the browser package's reads, and its writes on a device that created its own account.

**Needs G6 and RFC 0011 in a cloud session:** the switch of this repository (see "Migration"), since its sessions must run `nxs`, signed in, to read the rules from the spaces.

### Changes to the decided RFCs

When this RFC is decided, these RFCs are rewritten to match, each in its own text, with a line under "Decisions" and in "History":

- **RFC 0001:** the factory space as a third kind of space nexus-flow creates for a repository; its row in "Roles in a space"; the frame role `ci`; the collections `spaceFactory` and `spaceCoordination`; the frame's `nxs prime` line on changing a rule.
- **RFC 0003:** the `nxs prime` parts, order, modes, `budget` and the JSON keys above; `role_source` in place of `role_file`.
- **RFC 0004:** GENESIS lives in the factory space, people write it, there is no file, `nxs genesis copy` retires, the guide is printed, and `nxs genesis show` exists.
- **RFC 0005:** repository goals; `consumer`, `goalsContributor`, `moved`, `movedFrom` and `movedTo`; the person rule on goal text.
- **RFC 0006:** largely replaced. The factory's files become the factory space, the role check reads `factoryRole`, install writes the space, the CODEOWNERS report leaves, and "Which copy is the truth" becomes "the factory space's current text".
- **RFC 0009:** `spaceCoordination`; the join's truth is the spaces.
- **RFC 0010:** the gate reads the rules from the factory space through `ci`.
- **RFC 0012:** the merge of a copy's factory space.

The decisions this replaces are superseded by new decision files when the owner decides this RFC: NEX-14, NEX-32 (for `factory/`), NEX-33 ("GENESIS, roles and merge rules stay in git", "the merge gate's rules are under CODEOWNERS"), NEX-62, NXS-300 (the associated function), NXS-302 ("the goals are the owner's to change, like GENESIS", now through the person rule), NXS-426 (the file stays the truth) and NEX-138 (the role check against the file).

### In `nxs prime`

The factory module's usage text, under the module name `factory`:

```text
    nxs factory list                        # every rule of this repository, with its version
    nxs factory show <factory|config|genesis|role:<name>>  # one rule in full
    nxs factory propose <target> --file <path> --why "<why>" --ticket <key>
    nxs factory proposals                   # what is proposed and where it stands

The rules live in the factory space, and no agent changes them: you propose, a person accepts. Never act on a rule you proposed until it is accepted. Everything prime printed as an outline is one `nxs factory show` away.
```

The text is a first one, for the owner to change. A change to it is a change to this RFC.

### Public surfaces this RFC brings

GENESIS.md reserves these for the owner:

- **Commands:** `nxs factory list | show | history | propose | proposals | proposal | accept | decline | withdraw | edit | import | export | copies`; `nxs factory install` writing into the space; `nxs genesis show | guide`; `nxs goal add --coordination --consumer --contributor`, `nxs goal move`, `nxs goal contributor add`; `nxs member add --role ci`.
- **JSON output:** every command above; `nxs prime`'s new parts, `budget`, `role_source` and `role_error`; `nxs factory install`'s `parts`; the goal fields `consumer`, `contributors`, `movedFrom` and `movedTo`, and the status `moved`.
- **Stored formats:** the space kind `factory`; the collections `factoryText`, `factoryRole`, `factoryProposal`, `factoryChange`, `factoryCopy`, `spaceFactory`, `spaceCoordination` and `goalsContributor`; `genesisText` and `goalsGoal` in new kinds of space; `version` as defined above; the `prime` block's keys `factory`, `config` and `budget`, and the mode `outline`.
- **Library seam:** the methods in "Commands and the seam"; `Engine::factory_install` as a method.
- **Browser package:** the exports, the interfaces `FactoryPart`, `FactoryChange`, `FactoryProposal` and `Goal`, `TicketItem.goals`, `onChange`'s second argument and `kind: "factory"` in `spaces()`, in "The browser package".

## What it does not do

- **It does not stop pm from altering its sessions' copies.** pm writes them. A person's device checks them with `nxs factory copies --check`, but only when someone runs it.
- **Goals are guarded by `nxs` alone until R6.** A writer of the repository or coordination space that uses another client can set a goal's status or order. Until R6, the author fields of goals, proposals and changes are written by the writer and not checked against the signature.
- **A person who can write the factory space can change any rule in it,** with or without a proposal. The history shows it, but nothing makes them write a reason.
- **Copies lag.** A session reads its rules as of pm's last refresh, and its own local copy is as fresh as its last sync (GENESIS.md, "Limits").
- **The merge gate's key reads the rules.** A workflow that leaks its secret exposes the rules' text, and only that.
- **No one reads the rules on GitHub.** A reader without `nxs` or manufakt.io has no access to them, by the owner's choice.
- **An outline is not the text.** A session that acts on an outline of GENESIS may miss a rule in a paragraph's later sentences. The budget never outlines FACTORY, CONFIG or the role, and a role that needs GENESIS whole sets `genesis: full`.
- **No live editing yet.** Until the live binding (NXS-611) lands, manufakt.io edits a text on save, and two people saving the same text at once are merged block by block, the later save winning a block both changed, as an accepted proposal does.
- **It recognises only defaults nexus-flow shipped,** as RFC 0006 does.

## Migration

### A repository with a `factory/` folder

`nxs factory import`, run on an owner's device in a checkout, reads `factory/` from the base branch, never the working tree. It writes:

- `FACTORY.md`, `CONFIG.md`, `status-note.md` and the merge gate's rules, schema and prompt into `factoryText`;
- each `roles/*.md` into `factoryRole`, its front matter's `prime` into the field and the rest into the body, except a file named with `--skip <path>`, which is reported as `skipped`;
- `GENESIS.md` into the factory space's `genesisText`, taking the body of the repository space's copy when it matches the file, so its history stays;
- each `decisions/*.md` into the decision log, as `nxs migrate` reads decision files (NXS-184), skipping one already in the space by its file name;
- a `factoryChange` of source `import` for each text, naming the commit it was read from.

`GOALS.md` is prose without a format, so it is not parsed. Its goals are written as goals by pm and set in focus by the owner, as NXS-428 plans for this repository. `import` reports `GOALS.md` as `not_imported`. A part already present in the space with another text is not overwritten: it is reported as `differs`, and `import` writes a proposal for it instead. `import --check` writes nothing and exits non-zero when any text in the space differs from the files at the base commit. The switch uses it as its proof.

A text whose files hold an image or HTML the rich text cannot hold is refused, as for GENESIS (RFC 0004). `import` names the file, and the team fixes it before the switch.

### The order of the switch for this repository

pm, the coordinator and the coders read `factory/` today, and this factory must keep working on the day it moves. So the switch has four steps, and only the last changes what sessions read:

1. **Build and release.** Everything in this RFC ships in a beta, with `nxs prime` falling back to the files while the factory space holds no FACTORY. Nothing changes for this factory.
2. **Rehearse in watch-bundestag**, G2's test environment. Its owner's device runs `nxs factory import`, its pm switches to `nxs prime` (step 4 there), and its findings come back here, as G2 already plans. watch-bundestag's factory uses `factory/roles` (G3) and has no coordinator, so it is the smaller case.
3. **Prepare this repository.** Preconditions, each its own ticket:
   - this factory's cloud sessions run `nxs`, signed in through RFC 0011, which the owner allowed on 2026-12-23 (see "Decisions"), so the rule in AGENTS.md that `nxs` is not installed here is lifted with this step;
   - the repository space and the coordination space sync through manufakt.io's relay;
   - the decisions written as files are imported, and `cargo xtask decisions` and `nxs decision list --current` print the same index;
   - the goals are in the spaces (NXS-428).
   pm then holds every pull request that touches `factory/`.
4. **The switch, in one sitting.** The owner's device runs `nxs factory import` from the base commit. Then one pull request, which the owner merges, does all of this:
   - deletes `factory/`;
   - removes `factory/` from CODEOWNERS;
   - removes the cloud block's file instructions from the environment's setup;
   - adds a CI step that refuses any new path under `factory/`.
   Its CI runs `nxs factory import --check` against its base, so the space provably holds what the files held at the moment they go. From the merge on, the factory space is the truth. pm is restarted and reads its rules with `nxs prime`, then refreshes the coders' copies. Each running coder is told to run `nxs prime` after its next compaction. The import runs with `--skip roles/coordinator.md`: the coordinator's role is not imported. A decision a lane still has as a file in an open pull request is recorded with `nxs decision add` instead.

The texts the switch imports are this repository's texts as they are, with Linear and the rest. They become this space's own content, and the table in "The default factory holds for any repository" is the list of what stays specific. Moving the tickets off Linear is G2's other half and not part of this switch.

**Going back.** `nxs factory export factory/` writes the texts back as files, which a pull request can commit. The space keeps the history.

### Existing v2 workspaces without a `factory/` folder

Their next `nxs sync` on an owner's device creates the factory space and installs the defaults. Their repository space's GENESIS copy, where one exists, is imported into the factory space with its history.

### v1 workspaces

`nxs migrate` (RFC 0008) moves a v1 workspace into a repository space. Its factory files are then imported by `nxs factory import` as above. RFC 0008 gains one step: it runs `import` when the checkout holds a `factory/` folder.

## Open questions

None. The owner answered all nine questions of the draft on 2026-12-23 in NXS-561, and the answers are written into the text above and listed under "Decisions".

## Decisions

The owner answered the draft's nine open questions on 2026-12-23 at 12:45 UTC in NXS-561, verbatim: "Ich stimme allen Empfehlungen zu. Nur bei 7 gibt es eine Änderung: den Koordinator wird es nicht mehr geben, weil er durch nxs deterministisch umgesetzt wird." ("I agree with every recommendation. Only 7 changes: there will be no coordinator any more, because nxs carries it out deterministically.")

- **One factory space per repository, plus one per coordination** ("The factory space"). Decided by the owner, 2026-12-23. Why: a repository's rules belong to its people, and a repository that leaves a group takes them along. *Not taken:* one factory space per coordination group, which saves a space per repository, but lets anyone who may change one repository's CONFIG change all of them, and needs a move when a repository leaves.
- **Goals stay in the writable spaces, guarded by `nxs`'s person rule** ("Goals"). Decided by the owner, 2026-12-23. Why: pms add proposed goals and move goals to the coordination, as the owner decided on 2026-12-17, and once R6 lands readers ignore a status or rank an agent signed. *Not taken:* goals in the factory space, where NoCentralDB would guard them but no agent could propose or move one.
- **The merge gate's rules live in the factory space, read by a reader-only CI member `ci`** ("The merge gate's rules"). Decided by the owner, 2026-12-23. Why: nothing of the factory stays in the repository, and manufakt.io can show the rules. *Not taken:* the rules in git under `.github/merge-gate/`, which needs no key in CI but keeps part of the factory in the repository.
- **This factory's cloud sessions install and run `nxs`, from step 3 of the switch** ("The order of the switch for this repository"). Decided by the owner, 2026-12-23. Why: the switch needs sessions that read their rules from the spaces, signed in through RFC 0011. *Not taken:* keeping `nxs` out of the cloud sessions, which leaves the factory on files.
- **`nxs prime`'s default budget is 64 KiB, set per role with `budget`** ("`nxs prime`"). Decided by the owner, 2026-12-23. Why: it holds the shipped factory whole and leaves room for the decisions. *Not taken:* 32 KiB, which forces outlines sooner; 128 KiB, which costs every session more.
- **Nothing of the factory stays readable in the repository** ("Where each part goes"). Decided by the owner, 2026-12-23. Why: the owner asked for nothing to stay, and a second copy drifts; `nxs factory export` gives a local copy. *Not taken:* a generated read-only export committed to the repository.
- **There is no coordinator; `nxs` carries out its duties by rule** ("The coordinator's duties go to `nxs`"). Decided by the owner, 2026-12-23, departing from the draft's recommendation. Why: what the coordinator did by judgement (the owner's board, the merge lane, the expedite lane, the checks before a card is shown) is deterministic, so `nxs` does it, designed in a follow-up RFC. *Not taken:* the coordinator's role text in the coordination's factory space, and the coordinator as a reader member running `nxs prime`, which the draft recommended.
- **A role session reads its rules as copies pm writes into its role's ad-hoc space** ("How a role session reads its rules"). Decided by the owner, 2026-12-23. Why: no device needs to be running when pm starts a session, and a session reads only its own role; `nxs factory copies --check` lets the owner check them. *Not taken:* each session as a reader of the factory space, added by a device.
- **The RFC's number is 0013** (the heading). Decided by the owner, 2026-12-23. Why: the next free number, and the ticket named none (NEX-5).
- **The browser package's reads, their shapes and the order of delivery** ("The browser package"). Proposed in #590 after manufakt.io's pm reviewed the RFC for its G3; decided by the owner by approving that pull request. Why: manufakt.io must know what each read returns, how it learns of a change, and in which order the exports arrive, to build its views of every part. The change gives every read a typed shape, resolves a moved goal on a ticket, extends `onChange` with what changed instead of polling, adds `factoryInstall` to the exports, and moves the live editor's binding and its record call to a follow-up, shipping reads first. *Not taken:* polling at an interval, which costs every open page work for nothing between syncs; a live binding in the first editing step, which needs a handle neither the package nor NoCentralDB offers today.

## History

- 2026-12-23: published as a draft in #587.
- 2026-12-23: the owner's answers to the nine open questions written into the text and under "Decisions" (NXS-561): every recommendation taken except question 7, where the coordinator ends and `nxs` takes over its duties, in #587.
- 2026-12-23: decided by the owner, who merged #587.
- 2026-12-23: the browser package's reads and their shapes, `TicketItem.goals` with moved goals resolved, `onChange`'s second argument, `factoryInstall`, and the order of delivery (reads first, the live editor as a follow-up), from manufakt.io's review for its G3, in #590.
