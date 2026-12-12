# RFC 0001: nexus-flow on NoCentralDB

Status: Decided (2026-11-17)

This RFC sets the frame every NoCentralDB-backed module of v2 stores its data in: the NoCentralDB spaces nexus-flow uses, who is a member of them and with which role, how nexus-flow's NoCentralDB model is written and grown, where each member's local database lives and how `nxs` reads and writes it, how it syncs, how derived state such as readiness is computed, and which library seam manufakt.io calls. It follows `factory/GENESIS.md`, "Architecture and stack": tickets, decisions, goals and status notes live in NoCentralDB, "a ticket space per repository, and a coordination space per group of repositories", every read is local, and `nxs` is the only entry point. Once it is decided, the module RFCs (0002 to 0007) design their collections inside this frame, RFC 0008 designs the move from v1 into it, and a coding ticket can build the shared layer: the pin, the model build, opening a member's database, members, sync and the seam.

## What it solves

v1 keeps its state in a `.nxs/` workspace of its own: an op-log CRDT on SQLite (`crates/core`), its own signing keys and trust list (`crates/foundation`), its own sync protocol, background service and relay (`crates/sync`, `crates/service`, `crates/server`). v2 moves all of that onto NoCentralDB, so that nexus-flow keeps only what is its own: the modules' rules, the derived state and the `nxs` surface (GENESIS.md, "What we build"). The move is priority 1 (decision of 2026-11-15, "Priorities: migrate to NoCentralDB, then build the new factory, then the rest").

The owner and the agents need from this frame:

- **One place per repository** where a session finds that repository's tickets, decisions and status notes, and one shared place per group of repositories for goals and requests (GENESIS.md, "Work across repositories").
- **A signature on every change**, and a record of which role made it and which person commissioned that role (GENESIS.md, "What has to come back through me": "a ticket always shows who decided").
- **Reads that never wait for the network** (GENESIS.md, principle 3, and "Limits"), with deterministic JSON output.
- **Nothing lost on a branch switch or when a session ends** (principle 4): the local data outlives both.
- **One rule per derived state**, computed the same way by `nxs` and by manufakt.io (GENESIS.md, "Done is not yet on main").

The owner decided the frame's main choices before this RFC was written, and the text below carries them: the dependency and stop-gaps (NEX-13), the space layout (NEX-15), who a member is (NEX-16), the sync (NEX-17), the library seam (NEX-18), the ticket model (NEX-23), and "on main" against a configurable base branch (NEX-33). The owner decided the choices this RFC left open on 2026-11-17 (NEX-38): where the space id is committed, where the member databases live, the command names, how a session's invitation reaches its commissioner, that role sessions stay out of the coordination space, and the seam's crate name. On the same day the owner decided how a session is tied to the person who commissioned it: pm is an agent paired into that person's account, and every session pm starts is pm's sub-agent.

Out of scope, each in its own RFC: the collections and fields of each module (tickets 0002, decisions 0003, goals 0005, status 0007), human-readable ticket ids and what the ticket model is generated from (0002, from NEX-16, NEX-23 and NEX-24), and the move of v1 workspaces and their data (0008). GENESIS and the factory's files stay in git (NEX-14, NEX-33), so this RFC gives them no space; RFC 0004 and RFC 0006 design those modules.

NoCentralDB's own design is in nocentraldb/nocentraldb, `docs/rfc/`, all decided: 0003 keys and certificates, 0004 references, 0005 the schema and `model.lock.json`, 0006 the local view, 0007 the relay, 0008 membership and roles, 0009 the SDK, 0010 accounts. This RFC cites them as "NoCentralDB RFC", by number and section, and does not restate them; an RFC number without that prefix is one of nexus-flow's own. Where nexus-flow needs something NoCentralDB does not offer, it is a request on NoCentralDB under "What nexus-flow needs from NoCentralDB", not a workaround here.

## The design

### The dependency on NoCentralDB

nexus-flow depends on NoCentralDB's Rust SDK (`nocentraldb`, NoCentralDB RFC 0009) from crates.io at an exact version in the workspace `Cargo.toml`: `nocentraldb = "=0.2.0-beta.2"`, never a range, a git source or a path (decided by the owner, NEX-211). The pin moves deliberately, one pull request per move, and that pull request carries nothing else. Because `Cargo.toml` and `Cargo.lock` are code-owned, every move waits for the owner (decided in NEX-13).

Only one crate of nexus-flow depends on the SDK: the storage crate under the seam (see "The library seam"). Every other crate reaches NoCentralDB through it, so that a change in NoCentralDB's API at a pin move touches one crate.

When nexus-flow needs something NoCentralDB lacks, pm files it as a request on NoCentralDB's tracker. nexus-flow may build a stop-gap meanwhile, only behind its own seam, named as temporary in the RFC that brings it, with a ticket to remove it (NEX-13). This RFC brings two stop-gaps: the derived state (see "Derived state") and the author field a record carries until NoCentralDB can say who signed a change (see "Who decided"). When the RFC is decided, pm opens a ticket to remove each, blocked by the NoCentralDB request it waits for.

*Not taken:* a git revision pin, the form this RFC first chose while the crate was unpublished (it needs an allowed git source in `deny.toml` and clones the repository on every build), and vendoring a copy (two copies drift).

### Spaces

nexus-flow uses two kinds of NoCentralDB space. Rights apply to a whole space, and a link points only to an object in the same space, so the layout follows what must link to what.

| Kind | One per | Holds | Designed in |
| --- | --- | --- | --- |
| Repository space | Repository | The repository's projects and tickets, decisions, and status notes | RFC 0002, 0003, 0007 |
| Coordination space | Group of repositories | The group's goals, and the requests between its repositories | RFC 0005, and the RFC on work across repositories |

**One repository space per repository**, not one per module (NEX-15). Decisions and status notes point at tickets all the time, and only one space lets them use real links. The cost is that a member who may read tickets may also read decisions. When a team needs finer rights, a small extra space can be added later, the way NoCentralDB's sub-agent spaces work; this RFC designs none.

**A coordination space** joins a group of repositories. A repository belongs to at most one coordination space in v2. An object id is unique only within its space (NoCentralDB RFC 0009), so a record in a repository space refers to a goal or a request through an `nc.ref`, which carries the space id and the object id (NoCentralDB RFC 0005, RFC 0004). NoCentralDB defines the states of a reference it cannot resolve, for example when the reader is not a member of the other space (NoCentralDB RFC 0004); the module RFCs say how each is shown.

#### Creating and finding a space

`nxs init` in a repository creates the repository space when the repository has none, with the developer's device as its first admin (NoCentralDB RFC 0008), and writes the space's id into a committed file at the repository's root:

```toml
# nexus-flow.toml, committed. Holds no secret: a space id grants nothing.
format = 1

[space]
repository = "<NoCentralDB space id>"
coordination = "<NoCentralDB space id>"   # optional

[git]
base = "main"                             # the team's base branch, which "on main" is checked against
```

A session in a fresh clone or a cloud container finds its space by reading this file; it does not ask anyone. The file is committed so that every clone, worktree and branch names the same space. A space id is not a secret: holding it gives no access without a member key (requirement R1, met).

A relay creates a space only for an allowlisted creator (NoCentralDB RFC 0007). `nxs init` against a relay that does not allow the developer therefore creates the space locally. `nxs init` stays offline and reports only how the space syncs (`sync`: `relay` or `island`); the relay's refusal surfaces at the first `nxs sync`, which fails with `refused`, and in `nxs sync --status`, whose `refused` field names the space ("Sync"; decided by the owner, NXS-327). manufakt.io's relay admits a space by an admission its backend signs, not by an allowlist ("Sync"). Any other relay's allowlist admits an account by its identity, 64 lowercase hex digits, which `nxs account identity` prints and `Engine::account_identity` gives; with `--md` the command prints the identity alone on one line, so it goes into an allowlist as it is (NXS-308). A device that waits to be paired belongs to no account yet, so `nxs account identity` there fails with `not_found` and says to finish `nxs device join` first, and `Engine::account_identity` gives `None`. Without a relay, the space is created locally and stays in island mode (see "Sync").

`nxs space join-coordination <space id>` records a coordination space in the file once an admin of that space has added the repository's pm (see "Members"). `nxs init` never overwrites a `nexus-flow.toml` that already names a space (GENESIS.md: never overwrite a team's configuration).

`nxs init` also writes one plain line into `AGENTS.md` at the repository's root, the file where a session gets the instructions that always hold (GENESIS.md, "Decisions and rules"):

```markdown
Run `nxs prime` at the start of every session and after every context compaction, and read its whole output.
```

It appends the line only when no line of the file is this line yet, and creates `AGENTS.md` with only this line when there is none. It changes nothing else in the file and puts no marker around the line, so the line is not v1's managed block (`<!-- BEGIN NEXUS v:1`, RFC 0008), which it leaves as it is. It has no flag to leave the file alone: the line is how a project is told to use `nxs` (decided by the owner, NXS-337). Its output names what it did in the field `agents_md`: `added` or `present`. No hook runs `nxs prime`, because a hook usually cuts off its output: the line asks the session to run it, and the factory counts the sessions that skip it (decided by the owner, NXS-326). Claude Code reads `CLAUDE.md`, not `AGENTS.md`, unless `CLAUDE.md` imports it, so `nxs init` also appends the import line `@AGENTS.md` to `CLAUDE.md` at the repository's root when no line of that file is `@AGENTS.md` yet, and creates `CLAUDE.md` with only that line when there is none. It changes nothing else in `CLAUDE.md`, and names what it did in the field `claude_md`: `added`, `created` or `present` (decided by the owner, NXS-337). When `CLAUDE.md` is a symbolic link to `AGENTS.md`, or otherwise the same file, `nxs init` leaves it alone and reports `claude_md: present`, because Claude Code already reads `AGENTS.md` through it, and appending the import would make `AGENTS.md` import itself (decided by the owner, NXS-338).

*Not taken* (decided by the owner, NXS-326): a SessionStart hook that runs `nxs prime`, whether `nxs factory install` writes it or the project adds it (a hook usually cuts off the output); only printing the line for the developer to copy, or only naming it in the guide (a project can forget it). *Not taken* (decided by the owner, NXS-337): a flag that leaves `AGENTS.md` alone; leaving `CLAUDE.md` to the project, or writing the `nxs prime` line into it a second time.

*Not taken* (decided by the owner, NEX-38): a committed file inside `.nxs/`, next to where v1 kept its workspace (it mixes a committed file into a directory v1 ignores in git, which RFC 0008 would have to untangle); keeping the space id only in the local data directory (every clone and every cloud container would have to be told it by hand); and deriving the id from the git remote URL (a renamed or forked repository would silently get a new space).

### Members

A NoCentralDB member is a device, an agent or a sub-agent, each with its own keys (NoCentralDB `MemberKind`: `device`, `agent`, `subAgent`; NoCentralDB RFC 0003, RFC 0009). An account is a key pair that signs the certificates of its devices and agents; it is not a login, and no server holds it (NoCentralDB RFC 0010, "Adding a device or an agent to an account"). A device or an agent joins an account by pairing, which runs on a device that already belongs to the account; the agent receives a certificate, never the account key. A sub-agent holds no account: its parent agent signs its certificate when it adds it, so the chain runs sub-agent, parent agent, account (NoCentralDB RFC 0010, rule 4; RFC 0009, "Sub-agents and ad-hoc spaces"). nexus-flow uses five kinds of member:

| Member | NoCentralDB kind | Created | Keys live | Removed |
| --- | --- | --- | --- | --- |
| A developer's device | `device` | When the developer first runs `nxs init`, `nxs device join` or `nxs sign-in` on it, paired into the developer's account (NoCentralDB RFC 0010) unless it is the account's first device ("Sync") | In the device's key store (NoCentralDB RFC 0003, RFC 0009) | By the developer, when the device is retired or lost |
| pm | `agent` | When the pm session starts, paired once into the account of the developer who commissions it | In a key file beside pm's own member database, both created in the session (see "The local data on disk"); never written to the repository, the environment, a ticket or a log | When pm ends, or by the developer when a new pm takes over |
| A role session that pm starts (coder, legal, …) | `subAgent` of pm | When the session starts, added by pm | In a key file beside the session's own member database, as for pm | When the session ends, or by pm when it archives the session |
| manufakt.io | `device` of the person's account | When the person signs in to manufakt.io: it creates the person's account when it is the first device to sync through manufakt.io's relay, and pairs into the account otherwise (see "Sync"); the person then adds it to their spaces | Where manufakt.io keeps its device keys | By the person |
| The migration member | `agent` | When `nxs migrate` moves a v1 workspace, paired into the developer's account by their device for that one run (RFC 0008, "The migration member") | In its own member database under `migration/<run>/` | By the device, at the end of the run |

**One member per agent session** (NEX-16). Its role is the role on its trigger, for example `coder on NEX-42` or `pm`, and the chain of certificates says which person commissioned it: a coder is pm's sub-agent, and pm is an agent of the developer's account, so every change shows the chain person, pm, coder (decided by the owner on 2026-11-17). The person acts once per pm, when pm is paired, and never per session. The design names no particular person: nexus-flow is an open-source tool for any developer or team. How a ticket is written in that role (`NEX-42` or otherwise) follows RFC 0002.

**manufakt.io** joins as a device of the person's account, not as an agent: it is the person's own view onto their work and acts for them. Which device creates the person's account on manufakt.io's relay, and how the others pair into it, is described under "Sync".

#### The role record

NoCentralDB has no member names: an invitation carries a member id, its public keys and, for a device or an agent, a certificate and an account fingerprint, nothing else (NoCentralDB RFC 0003, RFC 0009). The role therefore lives in nexus-flow's own model. Each space nexus-flow uses holds a collection `spaceMember`, owned by this RFC, with one record per member nexus-flow added, and one, with role `owner`, for the device that created the space, which `nxs init` writes (decided by the owner, NEX-240; RFC 0002, "Ticket ids"):

| Field | Holds |
| --- | --- |
| `member` | The NoCentralDB member id |
| `role` | `owner`, `developer`, `pm`, `app`, `migration`, or the role of a session (`coder`, `legal`, …) |
| `ticket` | For a session: an `nc.ref` to the ticket it was started on, if any |

`owner`, `developer`, `app` and `migration` are roles of the frame itself, which name no role file (RFC 0006, "The factory's files"); `migration` is the role of the member that writes RFC 0008's move of a v1 workspace. The member that adds another writes its record in the same step. For a role session, and for pm, the member that adds it writes the record twice, in the repository space and in the session's ad-hoc space ("Roles in a space"), and `nxs prime` reads the session's role and ticket from the record in the ad-hoc space only (RFC 0003, "`nxs prime`"; decided by the owner, NXS-339, NXS-342). Who commissioned a member is not part of the record: it is the member's certificate chain, which NoCentralDB signs and checks.

#### Roles in a space

NoCentralDB's roles are reader, writer and admin, per space (NoCentralDB RFC 0008).

| Member | Repository space | Coordination space |
| --- | --- | --- |
| The owner's devices | admin | admin |
| Other developers' devices | writer; admin when the owner makes them one | writer |
| pm | admin, so it can add and remove the sessions it starts | writer |
| Every other role session (coder, legal, …) | writer | not a member |
| manufakt.io | the role of the device that pairs it, admin when an admin pairs it or when it creates the account; writer when manufakt.io lowers its own role | the same |
| The migration member | writer, for the run that adds it | not a member |

pm is admin of its repository space because it starts sessions, and starting one means adding its member. Other role sessions are writers: they change tickets and decisions but cannot add members. manufakt.io reads and writes in both kinds of space, as the person would from any of their devices. A role session is not a member of the coordination space: pm ranks the work against the goals and turns requests into tickets (GENESIS.md, "Goals set the focus", "Work across repositories"), so a coder never needs it; it sees a goal only as the unresolved `nc.ref` its ticket holds (decided by the owner, NEX-38). Making role sessions readers would add a second membership to add and remove per session, and pm, a writer there, could not add them. What a role session must see of the coordination space, the requests its tickets wait for, pm gives it as copies in an ad-hoc space of its own (see "Starting a role session"; RFC 0009, "Members and roles"; decided by the owner, NEX-82).

Every role session has that ad-hoc space, whether or not its tickets wait for a request: pm creates it when it adds the session, is its admin, and adds the session there as a reader. pm has one as well, which the device that adds pm creates ("Starting pm"). It holds the session's role record and the copies of requests, and nothing the session writes: the session's own work stays in the repository space (decided by the owner, NXS-339, NXS-342).

#### Adding another developer's device

An invitation from a device or an agent carries an account fingerprint. NoCentralDB adds a device of an account this device has never seen only once a person has compared that fingerprint. So adding another developer's device takes `nxs member add <invitation> --role <role> --fingerprint <fingerprint>`. The person gets the other developer's fingerprint by a second channel, not with the invitation, and passes it. `nxs` computes the fingerprint from the invitation itself and adds the device only when the two match. Without `--fingerprint`, or when they differ, it refuses with `forbidden`, so an unknown account is never added unchecked. `Engine::member_add` takes the fingerprint as an option. A device or agent of an account this device already knows needs no fingerprint (decided by the owner, NEX-234).

#### Joining a further device

A further device of a developer joins their account by NoCentralDB's pairing (NoCentralDB RFC 0010, "Adding a device or an agent to an account"), in three commands that agents can drive as well as people:

1. On the new device, `nxs device join --request` prints its invitation.
2. On a device already in the account, `nxs device pair <invitation>` pairs it and prints the answer.
3. On the new device, `nxs device join --answer <code>` completes the pairing.

Each prints JSON `{member_id, account_fingerprint, account_identity, state}` (decided by the owner, NEX-206; `account_identity` from NXS-294). Each also prints the text the next command takes, and `state` is `waiting` or `paired` (decided by the owner, NXS-275):

- `nxs device join --request` prints `{member_id, account_fingerprint, account_identity, state: "waiting", invitation}`.
- `nxs device pair <invitation>` prints `{member_id, account_fingerprint, account_identity, state: "paired", answer}`.
- `nxs device join --answer <code>` prints `{member_id, account_fingerprint, account_identity, state: "paired", invitation}`, where `invitation` is the new device's certified invitation.

`member_id` is the new device's member id in all three: the new device's database knows it from its first open (`Db::member()`, R16), and `nxs device pair` reads it from the invitation (`Invitation::member()`), so it is the same before and after the pairing. `account_fingerprint` and `account_identity` are `null` while the device waits.

NoCentralDB's pairing adds the new device as admin to every space where the pairing device is admin, as "the owner's devices: admin" in "Roles in a space" says. In the same step, `nxs device pair` writes the new device's `spaceMember` record in each of those spaces, with the pairing device's role, since the member that adds another writes its record (decided by the owner, NXS-275). A device paired for manufakt.io gets no role of its own: it is a device of the person like any other and gets the pairing device's role, so `nxs device pair` needs no flag and the invitation no field for it. When manufakt.io wants fewer rights in its browser, the browser lowers its own role to writer (decided by the owner, NXS-385).

`nxs device join` tells a device of an account from one still waiting to be paired by `Account::origin()`, which is `None` while a database waits to be paired (NoCentralDB RFC 0010, "The account space").

#### Starting pm

pm is paired once into the account of the developer who commissions it (NoCentralDB RFC 0010, "Adding a device or an agent to an account"):

1. The pm session runs `nxs session start --role pm --pairing`. It opens its member database for pairing from its first open (`OpenOptions::pairing()`; NoCentralDB RFC 0009) and prints a pairing request. The request holds nothing secret and may travel through any channel the developer trusts.
2. On one of their devices, the developer runs `nxs member pair <request>`, which pairs pm into their account as an agent (`account.pair` with kind `agent`) and prints the response.
3. pm runs `nxs session complete-pairing <response>` and holds a certificate from the developer's account, never the account key. The command prints the same shape as `nxs session start`, `{session, member, invitation}`, where `invitation` is pm's certified invitation for step 4 and `member` is pm's member id, the same one `nxs session start --role pm --pairing` printed (decided by the owner, NEX-265; R16). `nxs session invitation`, run as the session, prints the same again at any later time, since the invitation is derived from pm's own keys and database: a lost output costs no new pairing. Before step 3 completes, pm has no certified invitation, and `nxs session invitation` refuses with `conflict` and says to run `nxs session complete-pairing` first (NXS-309).
4. The developer's device adds pm to the repository space as admin and to the coordination space as writer, with `nxs member add <invitation> --role pm`. In the same command it creates pm's ad-hoc space (`createAdHoc`, with nothing copied), is its admin, adds pm there as a reader and writes pm's role record there, as pm does for each role session it starts ("Roles in a space"; decided by the owner, NXS-339, NXS-342).

A new pm, when the developer replaces one, is paired the same way.

A container, such as a Claude Code cloud session, is never a device: it never runs `nxs init` and never holds device keys. A device keeps its keys only in the platform's key store, and a container has none that `nxs` can reach, so `nxs init` there refuses with `no_key_store`, and its message names the steps above: `nxs init` on the developer's own device, then `nxs session start --role pm --pairing` in the session, `nxs member pair` on the device, and `nxs session complete-pairing` in the session (NXS-288). A session's keys live in a key file beside its member database ("The local data on disk").

#### Starting a role session

No secret travels between sessions. A starting session creates its own keys and hands pm an invitation; pm adds it.

1. The new session runs `nxs session start`. It opens its member database as a sub-agent (`OpenOptions::sub_agent()`; NoCentralDB RFC 0009, "Sub-agents and ad-hoc spaces") and prints its invitation (`ncdb-invite-…`): its member id and public keys, without a certificate. The `member` field of its JSON is the session's member id, which its database knows from its first open (`Db::member()`, R16) and which `nxs member add` shows pm again. The invitation holds nothing secret, and `nxs session invitation`, run as the session, prints it again in the same shape (NXS-309). It reaches pm as a session message through the agent framework, and where the framework cannot send one, as a comment on the session's ticket (decided by the owner, NEX-38). The fallback is needed today: a Claude Code cloud session cannot reliably message back ([how sessions reach each other](../research/2026-11-14-how-sessions-reach-each-other.md)), and the session cannot write to the repository space before it is a member, so the comment goes through the tracker in use until v2's own tickets carry it.
2. pm runs `nxs member add <invitation> --role <role> [--ticket <ref>]`. pm's `members.add` signs the sub-agent's certificate with pm's member key, adds it to the repository space as writer, and writes its `spaceMember` record there. In the same command pm creates the session's ad-hoc space (`createAdHoc`; NoCentralDB RFC 0009, "Sub-agents and ad-hoc spaces"), adds the session there as a reader, writes the same record there, and syncs. A sub-agent creates no space of its own; pm adds it to the spaces it works in (decided by the owner, NXS-339, NXS-342).
3. When the session's tickets wait for a request in the coordination space, pm writes a copy of each such request into the session's ad-hoc space; it does the same when it later links a ticket of a running session to a request. The session only reads the copies, and pm keeps their status current (RFC 0009, "Members and roles"; decided by the owner, NEX-47, NEX-82).
4. The new session's next sync finds itself a member and pulls its spaces.

In a cloud container this works the same: the keys are created in the container and die with it. A cloud environment holds secrets only as proxy-injected headers, which cannot carry a signing key, and a key stored in the environment would be shared by every session started there, which defeats one member per session.

*Not taken:* a session as an agent of its own unconfirmed account, tied to the person only by a `spaceMember` record its commissioner signs (answer 7a in NEX-38, which the owner replaced on 2026-11-17 once NoCentralDB had built pairing and sub-agents); and pairing every session into the person's account, which would ask the person to act for every session.

#### Ending a session's member

`nxs session end [--timeout <seconds>]` leaves every space the session's member holds, syncs (see "Sync"), and deletes its member database. It prints `{"session":"<id>"}`. `--timeout` is optional and has no default: without it the wait runs until nothing the member wrote is unconfirmed. It refuses with `conflict` when the wait times out, or when the member is the last admin of a space it holds, and then leaves the session as it was (NXS-310). A session that dies without ending leaves a member behind; pm removes it with `nxs member remove <member>` when it archives the session, and does so for every session it archives, from the repository space and from the session's ad-hoc space (RFC 0009, "Members and roles"). When the removed session was the only member of that ad-hoc space besides its admin, `nxs member remove` deletes the space, request copies included, since the repository space holds the originals; so a pm that has removed its sessions holds no ad-hoc space it is the last admin of, and ends cleanly (decided by the owner, NXS-372). Until NoCentralDB offers members that lapse on their own (requirement R5), a dead session's member stays a member until someone removes it. Its keys are gone with the container, so nobody can sign as it.

A removed member's past changes stay valid: NoCentralDB checks a change against the member's rights at the time it was made, up to the removal's cutoff (NoCentralDB RFC 0008, "The cutoff").

#### Who decided

Every change is signed by the member who made it, and every member's certificate chain leads to a person's account. A ticket's history should show, for every change, the role (`coder on NEX-42`), the person who commissioned it, and whether the owner signed it with one of their own devices; GENESIS.md's "a ticket always shows who decided" is then met without a field anyone can set by hand.

NoCentralDB checks every signature but offers no way yet to read who signed a given change or an object's history; `members.list()` returns the current members only (NoCentralDB RFC 0009). Reading a change's author is therefore a request (requirement R6). Until it lands, each module's records carry the member id of the member that wrote them, written by that member, which NoCentralDB does not check against the signature. That field is the second stop-gap of this RFC: it is temporary, and once R6 lands the modules read the signer instead and the field goes. How each module reads this into its records (for example the "Decided by" of a decision) is designed in its own RFC.

### The model

nexus-flow has one NoCentralDB model for the whole app, written and built the way NoCentralDB RFC 0005 describes, and committed in the repository:

```
model/
  model.ts           # the source, which `ncdb` reads by default; split into one file per module as it grows
  model.lock.json    # the built model, committed; the Rust code reads only this
```

**One model, both kinds of space.** A NoCentralDB model belongs to an app, not to a space. nexus-flow's model declares every collection of every module; the storage crate refuses to write a collection into a space of the wrong kind (a goal into a repository space, a ticket into a coordination space). That rule is nexus-flow's own, and the module RFCs say which kind of space each collection belongs to. The store knows a space's kind from a marker record written when the space is created: a collection `spaceKind` holding one object that names the kind (repository, coordination or ad-hoc). Every reader reads it, including a caller that opens the space by id alone through `Engine::open_space` and has no `nexus-flow.toml`; NoCentralDB spaces carry no type of their own. A write of a collection into a space of the wrong kind is refused with one code per required kind: `not_a_ticket_space` (a ticket outside a repository space, RFC 0002), `not_a_repository_space` (a status note, decision or migration record outside a repository space, RFC 0003 and RFC 0007) and `not_a_coordination_space` (a goal or request outside a coordination space); a write into a space whose kind the store cannot read is refused with `space_kind_unknown` (decided by the owner, NXS-225).

**Each module owns its collections.** A collection's name must match `^[a-z][A-Za-z0-9]{0,62}$` (NoCentralDB RFC 0005), so it has no separator. A collection's name is its module's name in lower case followed by the collection's own name in upper camel case: `ticketsTicket`, `decisionsDecision`, `goalsGoal`, `requestsRequest`, `statusNote`. The frame's own collections use the prefix `space`, as `spaceMember` does. Two module RFCs therefore never declare the same name.

**One fixed ticket model** for every repository (NEX-23). What it is generated from, and what NEX-24 carries over from Linear, is RFC 0002's. A team's own types and fields are not designed now; a later RFC can add them additively.

**The model only grows.** Schema changes in NoCentralDB are additive (NoCentralDB RFC 0005), and nexus-flow keeps to that: a field or collection, once in a decided RFC and on `v2`, is never renamed or removed. A change that would need one goes through a new collection and a migration, decided by the owner (GENESIS.md: a change to a stored format comes back to the owner).

**Building it.** NoCentralDB's `ncdb` tool builds the model and refuses a model that is not an additive change of the lock it builds over (requirement R4, met in part: see below). It runs in CI at the version the pin names, which needs Node 24 in the CI job: a change to `.github/workflows/`, which is code-owned and waits for the owner. A CI step rebuilds `model.lock.json` from the source and fails when it differs from the committed file, and runs `ncdb model build` over a scratch copy of the lock on the base branch, which applies the same additivity rule and refuses the same changes. `ncdb model check` cannot do this at NoCentralDB 0.1.0-beta.1: it also fails when the base lock is out of date, so it would fail every pull request that adds a field. CI moves to a lock-against-lock check once NoCentralDB offers one (decided by the owner, NXS-222). The Rust build reads only the committed lock (`include_str!`), so building `nxs` needs neither Node nor `ncdb`.

*Not taken:* a model per module (NoCentralDB has one model per app), and a generic field-value collection for team fields (NEX-23 decided one fixed model instead).

### The local data on disk

What replaces v1's `.nxs/`: each member nexus-flow runs as has one NoCentralDB database, which holds that member's view of every space it belongs to. That is NoCentralDB's design: each member on a device has one SQLite database, and a device with two members has two (NoCentralDB RFC 0006, "Where the view lives"); one SDK database is opened with one member's keys (NoCentralDB RFC 0009). The databases live outside the repository, in nexus-flow's data directory:

| Platform | Data directory |
| --- | --- |
| macOS | `~/Library/Application Support/nexus-flow/` |
| Linux | `$XDG_DATA_HOME/nexus-flow/`, else `~/.local/share/nexus-flow/` |
| Windows | `%LOCALAPPDATA%\nexus-flow\` |

```
<data dir>/
  device-<n>/             # a later device database, when `nxs device join --request --leave-account` paired the device beside the account it held; `nxs` opens the newest ("Sync")
  device/                 # the device member's NoCentralDB database, with all its spaces (NoCentralDB RFC 0006); its format is NoCentralDB's
  sessions/<session id>/  # one session member's database (db/), its key file (member.keys), once `nxs sync --relay` has run as the session its own settings (member.toml: its relay and its last sync, as device.toml holds the device's; NXS-230), and for pm the empty mark agent, so pm always reopens as an agent (NoCentralDB 0.1.0-beta.1 takes a member's kind only from the open options; decided by the owner, NEX-265); created by `nxs session start`, removed by `nxs session end`
  derived/<member id>/    # nexus-flow's rebuildable cache, if any (see "Derived state"); deletable at any time
  migration/<run>/        # the migration member's database and keys, for one run of RFC 0008's move; removed at its end
```

`NXS_DATA_DIR` overrides the directory, so that tests, cloud containers and several instances on one machine stay apart.

The data lives outside the working tree so that a branch switch, a second worktree or a fresh clone of the same repository opens the same database and loses nothing (GENESIS.md, principle 4). Every worktree of a repository names the same space in `nexus-flow.toml`, and the device member reads it from its one database.

Each session on a machine has a database of its own, which syncs like any other member's. Several sessions on one device therefore hold several copies of the same space and each pulls it once; that is the cost of one member per session.

*Not taken* (decided by the owner, NEX-38): the data inside the repository's `.nxs/`, as in v1 (lost on a fresh clone, duplicated per worktree, and easy to commit by mistake). The cost of the data directory is that a workspace is no longer visible in the repository, and deleting the repository leaves the databases behind. Also not taken: one shared database for every member on a device (NoCentralDB opens a database with one member's keys).

### Reading and writing

`nxs` finds the repository's root from the working directory, reads `nexus-flow.toml`, opens the database of the member it runs as, and answers from the spaces that file names.

- **No read touches the network.** Every read runs against the local database, through an index the model declares (every query in NoCentralDB runs through one). A read that would need data the database does not hold answers from what it holds; it never fetches.
- **A write commits locally.** It is signed by the member the command runs as and is visible to every later local read at once. Reaching the relay is sync's job, below.
- **The member a command runs as** is the session's member when `NXS_SESSION` names a running session, otherwise the device's member.
- **Output stays deterministic.** JSON when stdout is not a terminal (an agent's Bash tool, or a pipe such as `| jq`), and always with `--json`; Markdown with `--md`, in a terminal too; a formatted screen for a person when stdout is a terminal. Only whether stdout is a terminal decides; no environment variable is read. JSON and Markdown keep the same ordering and field rules as v1 (the decisions on golden JSON determinism stay in force). The formatted screen is not a contract: it may change without an RFC, and no agent reads it. The JSON fields of each module are designed in its RFC.

### Sync

v2 retires v1's own sync for NoCentralDB's relay (NEX-17). The relay cannot read content (NoCentralDB RFC 0007). A team chooses its relay:

- **One of NoCentralDB's example relays**, as NoCentralDB ships them.
- **A relay the team runs itself.** nexus-flow ships no relay software of its own, since `nxf-relay` retires; its documentation says how to run NoCentralDB's relay for a team.
- **manufakt.io's hosted relay.**

A member with no relay works in island mode.

**Using manufakt.io's relay.** The first device that syncs through manufakt.io's relay creates the person's NoCentralDB account, whether that device is a browser on manufakt.io or `nxs`, and every later device pairs into it (NoCentralDB RFC 0010, "Adding a device or an agent to an account"). manufakt.io's backend keeps the first account identity it learns for a manufakt.io account and refuses a second one, so one manufakt.io account has one NoCentralDB account. The backend learns the identity from the first admission it signs: manufakt.io's relay creates a space only for an account that presents an admission (NoCentralDB RFC 0015), its backend signs one for the account identity of a signed-in person, and the SDK fetches it when the relay refuses a space's genesis (`OpenOptions::admission`). Once `nxs` is signed in to manufakt.io, it asks the backend for the account's identity:

- **Unknown** (`{known: false}`): the backend holds no identity for the manufakt.io account yet. If the device already holds an account, that account becomes the person's account; otherwise `nxs` creates one. Either way, the first admission the backend signs for it records its identity.
- **Known, and the device's own** (`{known: true, identity}`, equal to the identity of the account the device holds): the device already holds the person's account, and it syncs.
- **Known, and another:** `nxs` pairs into that account, as "Joining a further device" describes. If `nxs` already holds an account of its own, it does not sync that account into manufakt.io's relay, and it does not set it aside on its own: `nxs sign-in` reports `account: "pair"` with `left_behind: true`, and `nxs device join` refuses with `conflict` while the device holds its own account, saying what would stay behind. Only `nxs device join --request --leave-account` pairs the device beside it: the new device database goes into `device-<n>/` beside `device/` (the next free number), and from then on `nxs` opens the newest one as the device's. The old database stays on the device untouched, with every space it holds and everything written there; `nxs` no longer opens it, and nothing is copied out of it. NoCentralDB cannot move a space from one account to another, so nothing leaves the person's sight without them choosing it (decided by pm, NXS-402).
- **Not readable** (the backend could not be asked, or did not answer): treated like known. `nxs` creates no account on an answer it could not read, so a second account never arises from a backend that was down; it pairs, or asks again later.

No link statement is written: the person has one account with one account key, which only their devices hold, and no server. This is how nexflowit-app's backend admits its accounts as well, and how manufakt.io signs in its browsers (manufakt.io RFC 0001, "Signing in and linking"), so the person meets one way of joining across the apps. How `nxs` signs in and carries the relay token that manufakt.io's relay asks for follows below. How manufakt.io hosts the relay and runs its sign-in is manufakt.io's side, and nexus-flow needs nothing from it beyond the library seam and the backend's answers above.

*Not taken:* linking the person's local account with a separate manufakt.io account (NoCentralDB RFC 0010, "Linking accounts drawn per database"), where both account keys sign a link statement. It leaves the person two account keys to keep and a link to sign for each of them, where pairing gives every device the one account.

**A token-gated relay.** manufakt.io's relay accepts a connection only with a relay token: its `$connect` authorizer reads `?access_token=` on the relay URL and accepts a short-lived token, valid for at most 900 seconds, with the scope `relay:connect`. `nxs` and the seam support such a relay. The SDK takes the relay as a function that gives its URL and runs before each connect (`OpenOptions::relay_with`), so a token is renewed whenever the SDK reconnects, also when one ends in the middle of a sync; nothing written locally is lost, since every write lands in the local database first. A relay without a token is set as before, with `nxs sync --relay <url>`.

**The relay token always comes from manufakt.io's backend.** The backend gets it from central-infra's broker by token exchange, with a client secret that never leaves the backend. No client secret sits on a device or in a cloud environment, which is how nexflowit-app protects its relay for its browsers and its desktop app alike. *Not taken:* a client secret of the relay's client in the cloud environment, with which `nxs` would get tokens from central-infra itself.

**Signing in to manufakt.io.** `nxs sign-in` signs the device in, the way nexflowit-app's desktop app signs in: through the system browser, with the authorization code flow and PKCE (S256), and a loopback redirect to `http://127.0.0.1:<any free port>/callback` (RFC 8252). It asks for the scopes `openid email groups offline_access app:api`, sends the backend's API as `resource` both to the authorization and to the token endpoint, and sends `prompt=consent`, without which the broker grants no `offline_access`. A machine without a browser has no way to sign in: the broker offers no device authorization grant (RFC 8628) to any client ("What it does not do"). The refresh token goes into the platform's key store, never into a file or the repository; the access token is held only in memory. `nxs sign-in` then asks the backend for the account's identity and acts on the answer as above. `nxs sign-out` revokes the refresh token at the broker where it can reach it, removes it from the key store, and leaves the device's database and account as they are. *Not taken:* a device flow, which asks the person to copy a code where a browser takes them through in one step, and which the broker does not offer.

The values belong to manufakt.io's stage, which `nxs sign-in --stage <stage>` chooses, `prod` unless given; the device keeps the stage it signed in to. The client id is a stage setting, not a constant. The relay URL has no path; the token goes into its query string, so `nxs`'s relay function gives, for example, `wss://sync.staging.manufakt.io/?access_token=<relay token>`. `nxs` sends the token even where a stage's relay does not check it yet, and nothing in `nxs` depends on a relay that lets a connection in without one:

| Setting | `prod` | `staging` |
| --- | --- | --- |
| Broker (issuer) | `https://id.nxsflow.com` | `https://id.staging.nxsflow.com` |
| Client (public, no secret) | `manufaktio-desktop` | `manufaktio-desktop` |
| API resource | `https://app.manufakt.io/api` | `https://app.staging.manufakt.io/api` |
| Backend | `https://app.manufakt.io/aws-blocks/api` | `https://app.staging.manufakt.io/aws-blocks/api` |
| Relay | `wss://sync.manufakt.io/` | `wss://sync.staging.manufakt.io/` |
| Relay token audience | `https://sync.manufakt.io` | `https://sync.staging.manufakt.io` |

**The backend's three calls.** The backend speaks JSON-RPC 2.0 at its endpoint, and `nxs` calls it with the broker's access token as `Authorization: Bearer`:

- `relayApi.token`, without parameters, answers `{accessToken, expiresAt}`, `expiresAt` in milliseconds since the epoch. `nxs`'s relay function adds the token to the relay URL and keeps it until 60 seconds before it ends; it adds a token only to the relay of the stage the device signed in to, never to another relay.
- `relayApi.admission`, with `{identity}`, the account's identity in 64 lowercase hex digits, answers `{admission}`, which the SDK fetches through `OpenOptions::admission` when the relay refuses a space's genesis (NoCentralDB RFC 0015).
- `relayApi.accountIdentity`, without parameters, answers `{known: true, identity}` or `{known: false}`, as used above.

An error carries the HTTP status as its code and the reason as its name. A 401 has `nxs` renew its access token with the refresh token and try once more; a 403 from `relayApi.token`, or a refresh the broker refuses, means the person must sign in again; a 503 or 500 is tried again later, by the SDK's own backoff; a 409 `RelayAdmissionOtherIdentity` refuses an admission for a second account of the person, and the space stays refused ("A relay that refuses a space's changes" below). That is how two devices that both created an account before either reached the backend learn of it: the later one's `nxs sync` fails with `refused`, its message says to run `nxs sign-in`, and that reports `pair` and `left_behind`, as for any device that holds an account of its own.

**When the sign-in lapses.** When the relay function cannot get a token because the device is not signed in, or the broker or the backend refused its sign-in, `nxs sync` fails at once with the error code `sign_in_required`, which says to run `nxs sign-in` again, instead of waiting for its timeout. `nxs sync --status` reports it as `sign_in: "required"`, from what the last renewal recorded and without the network. A backend that is only unreachable is not this case: the SDK keeps trying, and `nxs sync` ends in its usual timeout.

**Agent sessions on manufakt.io's relay.** pm and the sessions it starts run in containers without a browser and sign in nowhere. How a session reaches manufakt.io's backend for its relay token and its admissions is open: manufakt.io settles it with central-infra (CEN-58), and nexus-flow builds its part once that is settled (NXS-404). Whatever is settled, `nxs`'s part stays the one above, a relay function the SDK calls before each connect. Until then, a session does not sync through manufakt.io's relay.

**One relay per member database.** The SDK connects one database to one relay, and a relay per space was not taken (NoCentralDB RFC 0009, "The relay connection"). A member's repository space and coordination space therefore sync through the same relay, and the repositories of one coordination space must all use it. `nxs sync --relay <url>` sets the relay of the member it runs as, in that member's own configuration in the data directory, not in `nexus-flow.toml`: which relay a machine syncs through is the machine's choice, and a URL may carry a host a team keeps private.

**Sync runs while a database is open.** The SDK has no one-shot sync call: it syncs while the database is open, and offers pause and resume (NoCentralDB RFC 0009). nexus-flow uses that as follows:

- **A command** opens the database, does its work and closes it without waiting. A read never waits for sync; a write that the command closes before it is confirmed stays queued in the database and goes out the next time the member's database is open.
- **`nxs sync`** opens the database, waits until the initial sync is complete and nothing is behind or unconfirmed, then closes it. `--timeout <seconds>` bounds the wait; on timeout it reports what is still behind and exits non-zero. `nxs sync --watch` keeps the database open, and so syncing, until stopped, for a framework that runs a background task or a developer who keeps a terminal open.
- **`nxs session end`** runs the same wait before it removes the member, so a session's last writes leave before its database is deleted.
- **A relay that refuses a space's changes**, such as one that does not allow the space's creator, leaves them on this device for good: they reach no other member, and every later sync of the member reports them again. Once nothing else is behind, `nxs sync` then fails with the error code `refused`, names each such space with the relay's code for its first refused change (`not_allowed`, for a creator the relay does not allow) and how many changes it refused, and records no sync (NXS-228).
- **`nxs sync --status`** reports, from the local database and without the network, whether anything is unconfirmed, when the member last synced, and which spaces the relay refused changes of.

**Island mode.** With no relay, a member's database lives on its own: it keeps working, and its copies converge when they reconnect (GENESIS.md, "Limits"). `nxs sync` and `nxs sync --watch` then have no relay to wait for, so they fail with `validation` and say to set one with `nxs sync --relay <url>`; `nxs sync --status` reports `relay: null`. NoCentralDB designs peer sync between members (NoCentralDB RFC 0007, "Island mode"), but how two members find each other without a relay is left to a later NoCentralDB RFC (NoCentralDB RFC 0007, "What this RFC does not cover"). Until then, island mode serves one member per space in practice: the device's. Once members can find each other (requirement R11), several repositories on one device, each with its agents working in parallel, sync peer to peer without a relay, the coordination space they share included. A cloud session, on a machine of its own, needs a relay either way.

**What happens to v1's sync.** `crates/sync`, `crates/service` (the background sync service) and the `nxf-relay` in `crates/server` are not part of v2. They keep shipping from `main` as long as v1 does; on `v2` they are removed once RFC 0008's migration no longer needs them, and that removal is its own ticket.

*Not taken:* syncing at the start of every read (puts the network on the read path), and a background sync service as in v1 (one more process to install, supervise and update on every platform, which NEX-17 retired).

### Derived state

Readiness, blocked, focus and "on main" are never stored (GENESIS.md, "Done is not yet on main"). NoCentralDB reserves computed fields and views (`nc.reach`, `nc.view`) but has not designed them yet (requirement R7), so nexus-flow computes them itself, behind the seam.

- **Readiness and blocked** are computed by the storage crate from the dependency links in the repository space: it reads the tickets and their links through the model's indexes and walks the graph in memory. One input comes from outside that space: a ticket that waits for a request is blocked until the request is done, and the storage crate reads the request through the ticket's reference in the member's own copy of the coordination space, or through a copy of it in an ad-hoc space the member belongs to (RFC 0009, "A request blocks the tickets that wait for it"; decided by the owner, NEX-47). The rules themselves (what counts as done, as blocked) are RFC 0002's.
- **Focus**, which orders the ready work by the goals in focus, is computed the same way: the walk over epics and dependencies runs in the repository space, and the status and rank of each goal are read through the ticket's reference in the member's own copy of the coordination space (RFC 0005, "Ranking"; decided by the owner, NEX-61, NEX-63). A member without a copy of the coordination space gets no focus.
- **"On main"** is computed from the repository's local git: a ticket is on main when a commit reachable from the base branch `nexus-flow.toml` names (`[git] base`, `main` unless the team configures another) names the ticket in its title, squash merges included. A title may name tickets as a range: `NEX-13..NEX-23` names every ticket from NEX-13 to NEX-23 (decided in NEX-33). A ticket moved from v1 is also on main when such a title names its v1 id (RFC 0008, "How the ops are replayed"). It reads the local git and never fetches, so it is as fresh as the last `git fetch` of the base branch. A caller with no checkout (manufakt.io) gets `null`, meaning not known, instead of a guess.
- **A cache** under `derived/<member id>/` may hold what the computation found, keyed by the database's version and the git commit it read. It is rebuilt whenever either moves, never synced, and deleting it changes no answer.

This is a **stop-gap** under NEX-13: it is temporary, it lives only behind the storage crate's functions that return derived state, and once NoCentralDB's computed fields can express reach (R7), those functions read them instead and the in-memory walk within the repository space goes. The steps across a reference, to a request and to a goal, stay nexus-flow's for good, since NoCentralDB computes no value that follows a reference (NoCentralDB RFC 0004, "How a reference resolves").

### The library seam

v2 keeps one library seam, designed for manufakt.io, the owner's view onto nexus-flow (NEX-18). nexflow.it is not a v2 consumer: it stays on v1 from `main` until it decides its own move, and nothing in v2 serves its proprietary plugin.

The seam is the crate `nexus-flow-facade` in a new major version, with `Engine` as its entry point, as in v1 (decided by the owner, NEX-38). The same name then carries two incompatible lines, v1's on `main` for nexflow.it and v2's here; nexflow.it pins v1, and the major version says the rest. A new crate name was not taken: manufakt.io would rename its dependency for nothing. It is the only crate an embedder links. While v1's facade and `nxs` were still in the workspace on `v2`, v2's seam and binary were built under temporary names (decided by the owner, NEX-204); since NXS-194 removed v1's, they are `nexus-flow-facade` in `crates/facade` and `nxs` in `crates/nxs`. `nxs` is built on the same seam, and every `nxs` verb has a counterpart on it (the decision on CLI and library parity stays in force). The seam this RFC brings:

| Symbol | What it does |
| --- | --- |
| `Engine::open(repository: &Path)` | Opens the device member's database and the spaces `nexus-flow.toml` names |
| `Engine::open_space(space: SpaceId, git: Option<&Path>)` | Opens a space by id, for a caller without a checkout (manufakt.io); "on main" is then `null` |
| `Engine::as_session(session: SessionId)` | The same engine, opened on a running session's member database |
| `Engine::session_start`, `Engine::session_end` | Start and end a session's member, as `nxs session start` and `end` |
| `Engine::session_invitation` | Give the invitation of the session the engine runs as again, as `nxs session invitation` |
| `Engine::member_add`, `Engine::member_remove`, `Engine::members` | Add a member from its invitation with its role record and ticket tag (with the account fingerprint the person confirmed, for an account this device does not know), remove one, and list the current members with their role records |
| `Engine::member_retag` | Give a member a new ticket tag, as `nxs member retag` (RFC 0002, "Two members with one tag") |
| `Engine::account_identity` | The identity of the account the engine's member belongs to, as `nxs account identity`; `None` for a member that holds no account |
| `Engine::with_relay(url, admission)` | The same engine, syncing through a token-gated relay: `url` gives the relay URL with a fresh token before each connect, and `admission` fetches an admission for an identity; both go to the SDK as `OpenOptions::relay_with` and `OpenOptions::admission`. `nxs` passes its own, built from the device's sign-in to manufakt.io ("Sync"); an embedder passes its own |
| `Engine::sync`, `Engine::sync_status` | Wait until nothing is behind or unconfirmed, and report the sync state |
| `Engine::subscribe` | A stream of changes to the local database, for a view that redraws: one `Change { space, origin }` per fold, `origin` local or remote, bursts coalesced (requirement R3) |

Each module RFC adds its own reads and writes to `Engine` (tickets, decisions, goals, requests, status notes), with derived state computed inside, so manufakt.io never re-implements a rule.

What becomes of v1's crates on `v2`:

| Crate | In v2 |
| --- | --- |
| `foundation` | Retired. Its workspace, schema, signing and trust layers are NoCentralDB's job now. Repository discovery and `nexus-flow.toml` move into the new storage crate. |
| `core` | Retired. The op-log CRDT is replaced by NoCentralDB. RFC 0008's migration reads v1 data through it, and it is removed once the migration no longer needs it. |
| `facade` | Rewritten as the seam above, in a new major version. v1's facade keeps shipping from `main` for nexflow.it. |
| `sync`, `service`, `server` | Retired (see "Sync"). |
| `cli`, `memory`, `nxs-init`, `nxs-ui`, `guide`, `fold-ddb`, `plugin-probe`, `agent-sidecar`, and every other crate only v1 uses | Leave `v2` at the cut-over, except what `nxs migrate` needs to read v1: `foundation`, `core` and `memory`'s reducers. Those stay until a later release, which the owner sets, drops `nxs migrate`, at the earliest once every repository the owner owns has moved (decided by the owner, NEX-208). The others left in NXS-194, NXS-195 and NXS-354; `memory` stays as the library the move links, without v1's `nxm` command tree. |
| new: `store` | The only crate that depends on the NoCentralDB SDK: the model, opening member databases, members and role records, sync, derived state. Not public; the facade re-exports what an embedder needs. |

*Not taken:* embedders reading NoCentralDB directly (every embedder re-implements the derived state, and a model change breaks them), and the CLI as the only interface (a process per call, no types); both were options in NEX-18.

### In `nxs prime`

The frame's usage text, printed first, under the module name `nxs` (RFC 0003, "`nxs prime`"):

```text
    nxs sync                               # send your writes and fetch the others'; no read touches the network
    nxs sync --status                      # what is not confirmed yet, and when you last synced
    nxs prime                              # this text again, after a compaction

`nxs` prints JSON to an agent and Markdown with `--md`; `nxs <command> --help` lists the flags. A command runs as the session `NXS_SESSION` names.
```

RFC 0003 places it in `nxs prime`'s output; this RFC owns its text, and a change to it is a change to this RFC (decided by the owner on 2026-12-05, NXS-339). The text is a first one, for the owner to change.

### Public surfaces this RFC brings

GENESIS.md reserves these for the owner:

- **Commands**, flat rather than nested under one noun such as `nxs space member add`, which is longer to type and to read in a prompt (decided by the owner, NEX-38): `nxs init` (creates the repository space and `nexus-flow.toml`, writes the `nxs prime` line into `AGENTS.md`, and the import of `AGENTS.md` into `CLAUDE.md`), `nxs device join --request`, `nxs device join --answer <code>`, `nxs device pair <invitation>`, `nxs space join-coordination <space id>`, `nxs session start [--role pm --pairing]`, `nxs session complete-pairing <response>`, `nxs session invitation`, `nxs session end [--timeout <seconds>]`, `nxs member pair <request>`, `nxs member add <invitation> --role <role> [--ticket <ref>] [--tag <tag>] [--fingerprint <fingerprint>]`, `nxs member remove <member>`, `nxs member retag <member> <tag>`, `nxs member list`, `nxs account identity`, `nxs sync [--watch] [--status] [--timeout <seconds>] [--relay <url>]`, `nxs sign-in [--stage prod|staging]`, `nxs sign-out`, `nxs device join --request --leave-account`, `nxs release-notes [VERSION]` (the release notes embedded in `nxs` at build, of the installed version without an argument; `--json` gives `version`, `ring` and `markdown`, `--md` the notes file as is, and an alpha or a version whose notes are not embedded fails with `not_found`; decided by the owner, NXS-415), and `nxs self-update [--channel beta|stable]`, carried over from v1 unchanged: its flags, its JSON keys, the variables `NXF_BASE_URL` and `NXF_CONFIG_DIR`, and the channel in `~/.config/nxf/config.toml` (RFC 0008; decided by the owner, NXS-350, NXS-364). `--tag` and `nxs member retag` are RFC 0002's ("Ticket ids").
- **JSON output:** `nxs init` (among its fields, `account_identity`: the identity of the device's account, `null` while the device waits to be paired, `agents_md`: `added` or `present`, what it did to `AGENTS.md`, and `claude_md`: `added`, `created` or `present`, what it did to `CLAUDE.md`), `nxs device join --request` (`member_id`, `account_fingerprint`, `account_identity`, `state`, `invitation`), `nxs device pair` (`member_id`, `account_fingerprint`, `account_identity`, `state`, `answer`), `nxs device join --answer` (`member_id`, `account_fingerprint`, `account_identity`, `state`, `invitation`); `account_identity` is `null` while the device waits; `state` is `waiting` or `paired`, and `member_id` is the new device's member id in all three, `nxs session start` (`session`, `member`, and `invitation` or, with `--pairing`, `pairing_request`), `nxs member pair` (`response`), `nxs session complete-pairing` and `nxs session invitation` (`session`, `member`, `invitation`), `nxs member list` (`member`, `kind`: `device`, `agent` or `subAgent`, `role`, `ticket`, `parent`: the member that signed a sub-agent's certificate, or `null`; until R17 it is `null` on every row, a sub-agent's included, because NoCentralDB 0.1.0-beta.1 does not expose the signer (decided by the owner, NEX-231), `tag`: the member's ticket tag from its `spaceMember` record, or `null` when it has none, `tag_shared`: whether another current member of the repository space holds the same tag (RFC 0002, "Ticket ids"), `account`: the account fingerprint its chain leads to, `account_identity`: that account's identity on a member of this device's account, and `null` on a member of another account, whose identity NoCentralDB does not tell a member), `nxs member add`, `nxs member remove` and `nxs member retag` (the member they changed, as one row of `nxs member list`), `nxs account identity` (`account_identity`: the account's identity, 64 lowercase hex digits, which a relay's allowlist admits the account by; with `--md`, the identity alone on one line; on a device that waits to be paired it fails with `not_found`), `nxs sign-in` (`stage`, `account_identity`: the person's account identity as the backend knows it, or `null` when it knows none or could not be read, and `account`: `created`, `kept`, `same` or `pair`, for the four answers under "Sync": created here, the device's own account kept as the person's, already the person's, or to be paired into, and `left_behind`: `true` when the device holds an account of its own that pairing would leave behind), `nxs sign-out` (`stage`), `nxs sync --status` (`member`, `relay`, `sign_in`: `signed_in`, `required`, or `null` on a member that does not sync through manufakt.io's relay, `unconfirmed`, `synced_at`, `refused`: one entry per space the relay refused changes of, `{space, code, changes}`, with the relay's code for the space's first refused change and how many it refused, and empty when it refused nothing; NXS-228). `nxs device join` fails with `conflict` while the device holds an account of its own, unless `--leave-account` is given. `nxs sync` fails with the error code `refused` when the relay refused changes, with `validation` when no relay is set, and with `sign_in_required` when the device must sign in to manufakt.io again ("Sync").
- **Environment variables:** `NXS_SESSION`, `NXS_DATA_DIR`.
- **`nxs prime`:** the frame's usage text under "In `nxs prime`".
- **Library seam:** the `Engine` symbols in the table above, and `SpaceId`, `SessionId`, `Member` as the types they take and return, and `RelayError` (`SignInRequired` or `Unavailable`), what the functions given to `Engine::with_relay` answer when they give no URL or admission: `SignInRequired` makes `Engine::sync` fail at once with `sign_in_required`, and `Unavailable` leaves the retry to the SDK's backoff (NXS-403).
- **Stored formats:** `nexus-flow.toml` (`format = 1`), the `nxs prime` line `nxs init` writes into `AGENTS.md` and the `@AGENTS.md` line it writes into `CLAUDE.md`, `model/model.ts` and `model/model.lock.json` as nexus-flow's model, the collection-naming rule, the `spaceMember` collection, the author field each module record carries until R6, the data directory's layout, the stage the device signed in to, kept in `device.toml` as `[manufaktio] stage`, and the refresh token's entry in the platform's key store (service `nexus-flow`, account `manufaktio-<stage>`).

### What nexus-flow needs from NoCentralDB

Each requirement this design rests on is either met, with the NoCentralDB RFC that meets it, or a request pm files on NoCentralDB's tracker.

**Met:**

- **R1. A space id grants nothing.** A relay connection proves only that a member key is held, and whether that member may read or write a space is checked per request (NoCentralDB RFC 0007, "Opening a connection"); content is encrypted, and the relay cannot read it (NoCentralDB RFC 0001, "The design in one page"). Knowing a space's id therefore reads nothing, and the id can be committed.
- **R2. Join by invitation.** A new member creates its own keys and hands over an invitation, which an admin adds, so no secret travels (NoCentralDB RFC 0009, RFC 0003). A role name is not part of it, and nexus-flow keeps the role in its own `spaceMember` record.
- **R8. An agent in the person's account, and its sub-agents.** An agent is paired into an account and receives a certificate, never the account key (NoCentralDB RFC 0010, "Adding a device or an agent to an account"; built in Rust and TypeScript). A sub-agent opens with `OpenOptions::sub_agent()`, holds no account, and its parent's `members.add` signs its certificate (NoCentralDB RFC 0009, "Sub-agents and ad-hoc spaces"; RFC 0010, rule 4). The chain person, pm, coder is therefore NoCentralDB's own.
- **R3. Change notification.** A subscription re-runs its query after every fold, from a local write or a sync, without the network (NoCentralDB RFC 0006, "Reads never touch the network"; RFC 0009, "Subscribe"), for `Engine::subscribe`, which yields one `Change { space, origin }` per fold. The SDK's subscription names the change's origin, local or remote, and NoCentralDB publishes an in-process test relay for embedders, which the tests of `Engine::subscribe` sync through (NEX-227, NXS-228).
- **R4. An additive check.** `ncdb model check` says whether one `model.lock.json` is an additive change of another (NoCentralDB RFC 0005); it needs Node 24. Met in part: it also fails on an out-of-date base lock, so CI builds over a scratch copy of the base lock until NoCentralDB offers a check of one lock against another, which nexus-flow asks for (decided by the owner, NXS-222).
- **R9. A first sync for a new member.** A member that joins a space pulls the whole log from the relay (NoCentralDB RFC 0007, "Pull: read from a cursor"), so a new member with an empty database, such as a cloud container, gets the whole space.
- **R10. A pinnable SDK.** The Rust SDK opens a database from the committed lock, `Db::open(OpenOptions::new(include_str!(…)))`, with no build script, so it builds without `ncdb` (NoCentralDB RFC 0009, "The Rust SDK"). Met: 0.1.0-beta.1 is published to crates.io (2026-11-21).
- **R16. A member's own id before it is added.** `Db::member()` gives a database its own member id from its first open, and `Invitation::member()` the id an invitation names, so `nxs session start`, `nxs session complete-pairing`, `nxs device join` and `nxs device pair` print `member` and `member_id` (NEX-259; met by NoCentralDB 0.2.0-beta.2, built in NXS-286).
- Past changes of a removed member stay valid, up to the removal's cutoff (NoCentralDB RFC 0008, "The cutoff").

**Requests:**

- **R5. Members that lapse.** A member can be added with an expiry or a lease, so a session that dies without ending stops being a member on its own.
- **R6. Who signed a change.** An API that returns a change's author, and an object's history of changes with their authors, including members removed since. Today only the current members can be listed (NoCentralDB RFC 0009).
- **R7. Computed reach.** Computed fields or views (`nc.reach`) that express "every ticket this one depends on is done", so readiness need not be computed outside NoCentralDB.
- **R17. Who signed a sub-agent's certificate.** The signer as `parent: Option<MemberId>` on the SDK's `MemberInfo`, `None` for devices and agents, so `nxs member list` can print a sub-agent's `parent` (NEX-231).
- **R11. Finding a peer without a relay.** How two members on one device or one network find each other for peer sync, which NoCentralDB RFC 0007 leaves to a later RFC; until then island mode serves the device's member only, and several repositories with their agents on one device cannot share a space without a relay.

## What it does not do

- **`member list` does not say who added a sub-agent, until R17.** Its `parent` is `null` on every row, so for a sub-agent `null` means "not known yet", not "no parent". This stop-gap is temporary and is removed once R17 lands (NEX-231).
- **It does not yet say whether a record was edited or holds a conflict.** NoCentralDB 0.1 offers no `space.inspect`, so field conflicts and edits cannot be detected yet; only deleted objects can. Until it does, every `edited` and `conflict` key that RFC 0003, RFC 0005, RFC 0007 and RFC 0009 put in their JSON is `null`, never `false`, so a reader never sees a confident "not edited"; the key keeps its place, and NEX-203 fills it once NoCentralDB can inspect a space (decided by the owner, NEX-209).
- **It does not protect one module from another.** Rights apply to a whole space: a writer of the repository space can change its tickets, its decisions and its status notes alike. A decision record is protected from being edited away by the design of nexus-flow's RFC 0003 and by the signatures, not by a right.
- **It cannot add a member offline.** A member added on a machine that is offline becomes usable only once that change reaches the relay and the new member has synced. Until then the new session can do nothing in the space.
- **A lost session loses its unsynced writes.** The keys and the database die with the container. Writes a session made but did not sync are gone; that is why `nxs session end` waits until nothing is unconfirmed, and why a session that dies without ending can lose its last writes.
- **A lost only-admin device cannot be replaced.** Account recovery does not restore a device's space rights: a recovered account's spaces come back only when one of their members adds the new device (NoCentralDB RFC 0009, `AccountRecovered`). If the lost device was a space's only admin, nobody can add or remove members of that space again. `nxs init` says so and recommends a second admin device.
- **A dead session's member stays until removed.** Until R5 exists, a session that dies without `nxs session end` remains a member until its commissioner removes it. Nobody can sign as it, because its keys died with it.
- **pm must be paired by a person, and from its first open.** NoCentralDB cannot link an agent that already holds an account of its own (NoCentralDB RFC 0010), so a pm session opens for pairing from its first open, and a developer pairs every new pm on one of their devices.
- **A session is pm's sub-agent, so pm's member matters to it.** pm removes its sessions when it archives them; a pm that is replaced while its sessions still run stays a member until they have ended.
- **"Who wrote this" is a field, not a checked signature,** until R6: a module record's author field is written by the writer and not checked against the change's signature.
- **A relay can withhold or delay changes.** The relay cannot read or forge content, but it can hold changes back. A session can then act on an old state, for example take a ticket that another session already took. `nxs sync --status` shows what is unconfirmed; nothing detects a relay that withholds on purpose.
- **On manufakt.io's relay, an account of the device's own stays behind.** When the person's account is already known there, `nxs` pairs into it and does not sync the account it held before into manufakt.io's relay. NoCentralDB does not move a space from one account to another, so what that account's spaces hold does not reach manufakt.io's relay.
- **A machine without a browser cannot sign in to manufakt.io.** `nxs sign-in` needs the system browser, and central-infra's broker offers no device authorization grant to any client, so a headless machine does not sync through manufakt.io's relay. A sign-in for it would be a request to central-infra of its own.
- **A session does not sync through manufakt.io's relay yet.** How an agent session reaches manufakt.io's backend for its relay token waits for CEN-58 (NXS-404), so until then pm and its sessions sync through another relay or in island mode.
- **A sign-in lasts as long as its refresh token.** When the broker refuses the refresh token, or the person signs out, the device's sync through manufakt.io's relay stops with `sign_in_required` until the person signs in again; its local work goes on.
- **One relay per member.** A member syncs all its spaces through one relay, so the repositories of one coordination space must use the same relay.
- **Every read is as fresh as the last sync** (GENESIS.md, "Limits"). A command does not wait for sync, so a read can miss what another member wrote since.
- **Island mode reaches no one else, yet.** Without a relay, a space is the device member's alone until R11: until members on one device can find each other, the sessions there and the repositories that share a coordination space cannot sync with each other. A cloud session needs a relay either way.
- **"On main" is as fresh as the last `git fetch`** of the base branch, and is not known (`null`) to a caller without a checkout.
- **Derived state is computed in memory:** the walk within a repository space until R7 lands, and the steps across a reference to a request or a goal for good. It costs time in proportion to the space's tickets and links, on every read that needs it, unless the cache is fresh.
- **A ticket cannot link to a goal or a request.** They live in another space; a ticket names them through an `nc.ref`, which stays unresolved for a reader who is not a member there.
- **A repository belongs to at most one coordination space** in v2.

## Migration

This RFC moves no data. A v1 workspace (`.nxs/`) is left as it is: v2 neither opens nor changes it, and v1 keeps working from `main`. RFC 0008 designs the move of a v1 workspace and its data into the spaces described here, including workspaces that v1 syncs across several devices; until it is decided, `nxs init` on v2 creates an empty repository space beside an existing `.nxs/` and says that the v1 data has not been moved.

## Open questions

None. The owner answered them on 2026-11-17 (NEX-38), and the answers are written into the text above.

## Decisions

- **A role session gets copies of the requests it waits for, in an ad-hoc space pm gives it** ("Roles in a space", "Starting a role session", "Ending a session's member"). Decided by the owner on 2026-11-20 (NEX-47, NEX-82), with RFC 0009 (#158). Why: a request now blocks the tickets that wait for it, for every reader, so a coder must see the request's status, and pm, a writer of the coordination space, cannot add members there. *Not taken:* role sessions as readers of the coordination space, which replaces the opening this RFC left for it (NEX-40); pm as an admin of the coordination space; the owner's device adding every session. The roles table stays: role sessions are not members of the coordination space.
- **Readiness reads a request across spaces** ("Derived state"). Decided by the owner on 2026-11-20 (NEX-47), with RFC 0009 (#158). Why: a ticket that waits for another repository's work must not read as ready to anyone. *Not taken:* readiness from the repository space alone, with pm holding a waiting ticket back.
- **Focus joins the derived state** ("Derived state"). Decided by the owner on 2026-11-20 (NEX-61, NEX-63), with RFC 0005 (#161). Why: the goals in focus order the ready work, and that order is computed on read like readiness. *Not taken:* focus for a ticket's direct references only.
- **`migration` joins the frame's roles, with a member of its own** ("Members", "The role record", "Roles in a space", "The local data on disk", and the v1 id in "Derived state"). Decided by the owner on 2026-11-20, when deciding RFC 0008 (#172); the v1 id in "on main" is NEX-78. Why: every change of the move is signed by a member whose role says it moved the data, and a v1-era commit names a moved ticket by its v1 id. *Not taken:* writing the move as the device's own member; a sub-agent, which a device cannot add.

- **The SDK is pinned from crates.io at an exact version** ("The dependency on NoCentralDB", R10). Decided by the owner on 2026-11-21 (NEX-211). Why: the git pin was chosen only because the crate was unpublished, and NoCentralDB 0.1.0-beta.1 is on crates.io; an exact version keeps every move deliberate. *Not taken:* keeping the git revision pin.
- **v2's seam and binary use temporary names until the cut-over** ("The library seam"). Decided by the owner on 2026-11-21 (NEX-204). Why: one workspace cannot hold two packages named `nexus-flow-facade` or two `nxs` binaries, and v1 keeps working on `v2` until v2's replaces it, which keeps the weekly merge of `main` easy. *Not taken:* removing v1's facade and binary from `v2` first.

- **A session's keys are in a key file beside its member database** ("Members", "The local data on disk"). Decided by the owner on 2026-11-23 (NEX-226). Why: NoCentralDB 0.1.0-beta.1 keeps a member's keys either in the platform key store or in a key file the app names, never inside the database, and a cloud session has no key store; the file lives in the container's data directory, so the keys still die with the container and never reach the repository, the environment, a ticket or a log. *Not taken:* the key store when one exists and a file otherwise, a second path for the same thing; waiting for NoCentralDB to keep keys inside the database.

- **`Engine::subscribe` yields one `Change { space, origin }` per fold, and waits for NoCentralDB** ("The library seam", R3). Decided by the owner on 2026-11-23 (NEX-227). Why: a view needs to know which space changed and whether the change was local or came in by sync, and NoCentralDB 0.1.0-beta.1 exposes neither the origin nor a test relay for embedders, so nexus-flow asks NoCentralDB for both and builds the stream once they ship. *Not taken:* a subset without the origin, whose item type would change later; NoCentralDB's query pages as the item type; dropping the origin.
  Lapsed in part on 2026-12-12 (NXS-286): NoCentralDB ships the change's origin and a test relay, and `Engine::subscribe` yields `Change { space, origin }`; the item type stands.
- **A space's kind is a marker record written at creation** ("The model"). Decided by the owner on 2026-11-27 (NEX-205). Why: a space opened by id alone has no `nexus-flow.toml`, and NoCentralDB spaces carry no type, so the kind-of-space rule needs a source every reader has. *Not taken:* deriving the kind from the collections the space holds, which leaves an empty space without a kind and lets one mistaken write change it; only `nexus-flow.toml`, which would refuse manufakt.io's ticket writes.
- **Another developer's device is added with the fingerprint the person confirmed** ("Adding another developer's device", "The library seam", "Public surfaces this RFC brings"). Decided by the owner on 2026-11-29 (NEX-234). Why: NoCentralDB adds a device of an unknown account only once a person has compared its fingerprint, and a flag keeps that comparison without a prompt, which agents cannot answer. *Not taken:* an interactive prompt that shows the fingerprint and asks for a yes; leaving a second developer out of v2 for now.
- **A further device joins by NoCentralDB's pairing, in three commands** ("Joining a further device", "Public surfaces this RFC brings"). Decided by the owner on 2026-11-29 (NEX-206). Why: it matches NoCentralDB RFC 0010 and stays scriptable, so agents can drive it. *Not taken:* one interactive command that shows a QR code and waits, which agents cannot drive.
- **`nxs session start` prints `member: null` until NoCentralDB gives a sub-agent its own id** ("Starting a role session", R16). Decided by the owner on 2026-11-29 (NEX-259). Why: NoCentralDB 0.1.0-beta.1 exposes no member id for a sub-agent before an admin adds it, nobody needs the id at start because pm adds a session by its invitation, and the field keeps its place. *Not taken:* computing the id from the invitation's bytes, which re-implements an SDK internal and breaks silently when the pin moves.
  Lapsed on 2026-12-12 (NXS-286): its condition, R16, was met, and `nxs session start` prints the member's id.
- **`nxs session complete-pairing` prints `{session, member, invitation}`, and pm's session folder holds an empty `agent` mark** ("Starting pm", "The local data on disk", "Public surfaces this RFC brings"). Decided by the owner on 2026-11-29 (NEX-265). Why: pm reads one shape whether it started as a sub-agent or was paired, and step 4 needs only the certified invitation; NoCentralDB takes a member's kind only from the options a database is opened with, so without the mark a reopened pm could come back as the wrong kind. *Not taken:* the shape of `nxs device join` plus the invitation; keeping the layout and waiting for an SDK accessor for a database's own kind.
- **`member list` prints `parent: null` until NoCentralDB exposes a sub-agent's signer** ("Public surfaces this RFC brings", R17, "What it does not do"). Decided by the owner on 2026-11-29 (NEX-231). Why: NoCentralDB 0.1.0-beta.1 does not expose who signed a sub-agent's certificate, `null` is correct for devices and agents, and the gap is asked of NoCentralDB as NEX-211 asks. *Not taken:* refusing `member list` when a sub-agent row would print, which fails as soon as a session member exists; storing the adder in `spaceMember`, which this RFC keeps out of the record.
- **`nxs device join` and `nxs device pair` each print the text the next command takes, with `member_id: null` from `join` until R16** ("Joining a further device", "Public surfaces this RFC brings"). Decided by the owner on 2026-11-30 (NXS-275). Why: the three commands must chain, as `complete-pairing` does (NEX-265), and a waiting device does not know its own id, the same gap as R16 (NEX-259). *Not taken:* another shape or other state names.
  Lapsed in part on 2026-12-12 (NXS-286): R16 was met, so `member_id` is the device's id from `join` on; the rest of the decision stands.
- **A paired device is admin where the pairing device is admin, and `nxs device pair` writes its `spaceMember` record** ("Joining a further device"). Decided by the owner on 2026-11-30 (NXS-275). Why: NoCentralDB's `account.pair` does this, it matches "the owner's devices: admin", and the member that adds another writes its record. *Not taken:* pairing as a writer and having an admin add the device as `developer`, which waits for `--fingerprint` (NEX-257).
- **Until the pin moves to 0.2.0-beta.1, a probe tells a device of an account from one waiting to be paired** ("Joining a further device"). Decided by the owner on 2026-11-30 (NXS-275). Why: NoCentralDB 0.1.0-beta.1 has no public accessor, the probe uses only documented public behaviour and changes nothing, and 0.2.0-beta.1 brings `Account::origin()`, which replaces it (NXS-277). *Not taken:* refusing `nxs device join` on an existing device database until the accessor ships; reading the SDK's private version byte.
  Lapsed on 2026-12-12 (NXS-286): the pin moved past 0.2.0-beta.1, and `Account::origin()` replaced the probe.
- **`edited` and `conflict` are `null` until NoCentralDB can inspect a space** ("What it does not do"). Decided by the owner on 2026-11-29 (NEX-209). Why: NoCentralDB 0.1 cannot detect field conflicts or edits, and `null` says "not known" where `false` would claim "not edited" about a record that may have been edited. *Not taken:* `false`, which can be wrong; leaving the keys out, which changes the JSON's shape later.
- **Everything only v1 uses leaves `v2` at the cut-over, except what `nxs migrate` needs** (the crate table under "The library seam"). Decided by the owner on 2026-11-29 (NEX-208). Why: one rule instead of one decision per crate, and `nxs migrate` keeps reading v1 until every repository the owner owns has moved; a later release, which the owner sets, drops it and the crates it needs. *Not taken:* deciding crate by crate, in a ticket each, as each module lands.
- **`nxs init` writes the line asking for `nxs prime` into the project's `AGENTS.md`, imports `AGENTS.md` into `CLAUDE.md`, and no hook runs `nxs prime`** ("Creating and finding a space", "Public surfaces this RFC brings"). Decided by the owner on 2026-12-05 (NXS-326, NXS-337). Why: a hook usually cuts off `nxs prime`'s output, `AGENTS.md` is not a memory file but where a session gets the instructions that always hold, the line is how a project is told to use `nxs`, and Claude Code reads `AGENTS.md` only through `CLAUDE.md`. *Not taken:* a SessionStart hook, written by `nxs factory install` or added by the project; printing the line for the developer to copy; naming it only in the guide; a flag that leaves `AGENTS.md` alone; leaving `CLAUDE.md` to the project.

- **`nxs prime` prints this module's usage text** ("In `nxs prime`"). Decided by the owner on 2026-12-05 (NXS-339, question 1, answer (a); comment of 2026-12-05 17:49:50 UTC, "Ich stimme den Empfehlungen zu"). Why: a session gets the few commands it needs at its start and after every compaction, from text compiled into the binary as v1's is, and each module's RFC owns its text; RFC 0003 places it. *Not taken:* one line pointing to `nxs guide`; no usage text.

- **A `CLAUDE.md` that is `AGENTS.md` is left alone and reported as `present`** ("Creating and finding a space"). Decided by the owner on 2026-12-05 (NXS-338, answer (a); comment of 2026-12-05 19:12:08 UTC, "(a)"). Why: when `CLAUDE.md` is a symbolic link to `AGENTS.md`, Claude Code already reads the `nxs prime` line through it, appending `@AGENTS.md` would write the import into `AGENTS.md` itself, and `present` reads correctly to an agent with no new value to document. *Not taken:* a new value `claude_md: linked`; replacing the link with a `CLAUDE.md` that holds only `@AGENTS.md`, which changes a layout the project chose.
- **Every role session has an ad-hoc space of its own, where it is a reader and pm writes its role record** ("Roles in a space", "The role record", "Starting a role session", "Ending a session's member"). Decided by the owner on 2026-12-05 (NXS-339, question 7, comment of 2026-12-05 22:37 UTC; NXS-342). `nxs member add` creates the space, adds the session as a reader and writes the session's role record there as well as in the repository space, and the device that adds pm does the same for pm; `nxs prime` reads the role from the ad-hoc space only; the copies of requests (NEX-82) go into the same space. Why: one space per session holds everything pm gives it, and the role a session reads at every start comes from a space only pm writes. *Not taken:* an ad-hoc space only for a session whose tickets wait for a request; the role record in the repository space alone.
- **`nxs member remove` deletes the ad-hoc space it empties** ("Ending a session's member"). Decided by the owner on 2026-12-08 (NXS-372, option A). Why: since NXS-342 pm's session administers one ad-hoc space per role session, NoCentralDB refuses to let the last admin leave, so `nxs session end` (NXS-310) refused pm's end while any such space stood; a space whose only reason was the removed session goes with it, and `session end` stays a pure leave and wait. *Not taken:* `session end` deleting the ad-hoc spaces it is the last admin of, which makes ending a session delete things and cuts a running role session off from its role record; handing the admin role to the device that added the session, which needs that device at the session's end and leaves spaces nobody cleans up.
- **On manufakt.io's relay, the first device creates the person's account and every later device, `nxs` included, pairs into it; no link statement is written** ("Sync", "Members", "Creating and finding a space"). Decided by the owner on 2026-12-09 (NXS-383, comment of 2026-12-09 06:49:55 UTC, "Ich würde sagen ja", with the instruction to look at how nexflowit-app solved it). Why: manufakt.io changed its request NX1 (its owner's decision MAN-29, following nexflowit-app): its backend keeps the first identity per manufakt.io account and refuses a second, so a browser and `nxs` join the same account the same way. Signed in, `nxs` asks the backend for the account's identity; unknown, it creates the account and records the identity through an admission the backend signs (NoCentralDB RFC 0015); known, it pairs in and does not sync an account of its own into that relay. *Not taken:* linking the local account with the manufakt.io account (NoCentralDB RFC 0010, "Linking accounts drawn per database"), which this RFC described until then.
- **A device paired for manufakt.io gets the pairing device's role, not a role of its own** ("Roles in a space", "Joining a further device"). Decided by the owner on 2026-12-09 (NXS-385, comment of 2026-12-09 06:56:39 UTC, "Passt", on pm's recommendation). Why: when a repository starts on manufakt.io, its browser is the first device, creates the account and must be admin to pair `nxs` in as admin, so a fixed writer role for every device paired for manufakt.io fits only one of the two ways in. manufakt.io can lower its own browser to writer with the call it asked for. *Not taken:* a role `app`, a NoCentralDB writer, for a device paired for an app, set by a flag on `nxs device pair` or a field in the invitation.
- **`nxs` and the seam support a token-gated relay; the relay token comes from manufakt.io's backend, and `nxs` signs in through the system browser** ("Sync", "The library seam", "Public surfaces this RFC brings"). Decided by the owner on 2026-12-09 (NXS-388, comment of 2026-12-09 07:04:22 UTC, "Ich stimme der Empfehlung zu", to pm's recommendation of 07:02, made after reading how nexflowit-app does it). Why: manufakt.io's relay accepts only connections with a short-lived relay token. The backend gets the token by token exchange, so no client secret sits on a device or in a cloud environment; `nxs` signs in as nexflowit-app's desktop app does, with PKCE through the system browser and the refresh token in the key store; the SDK renews the token through `OpenOptions::relay_with`, so no request to NoCentralDB is needed. The broker client is the existing public `manufaktio-desktop` (central-infra, CEN-59), and the backend's calls are manufakt.io's (MAN-54). How agent sessions reach the backend waits for CEN-58. *Not taken:* a device flow for a machine without a browser, which the broker offers to no client (central-infra, CEN-59); a client secret of the relay's client in the cloud environment.
- **On manufakt.io's relay, an account the device already holds becomes the person's when the backend knows none, an unreadable answer is treated like a known one, and a device that holds another account pairs beside it only when the person says so** ("Sync", "The local data on disk"). Decided by pm on 2026-12-09 (NXS-402, points 2 and 3, as nexflowit-app does it; points 1 and 4, option (b)). Why: the first device's account is the person's account whether `nxs` created it now or earlier, and creating an account only on a clear "unknown" keeps a backend that was down from making a second one. `nxs device join` refuses with `conflict` while the device holds its own account, and `--leave-account` pairs into `device-<n>/` beside it, leaving the old database untouched. *Not taken:* creating a fresh account beside the one the device holds; treating an unreadable answer as unknown; pairing beside the old account without asking (nexflowit-app's way, which puts its data out of sight); copying its spaces into the person's account, which needs a copy design per module.
- **`nxs self-update` is part of the public surface, as v1 has it** ("Public surfaces this RFC brings"). Decided by the owner on 2026-12-08 (NXS-364, question 2 (a)). Why: NXS-350 keeps it in v2, and a command agents and installers call belongs in the documented surface. *Not taken:* leaving it outside the documented surface.

## History

- 2026-11-15: published as a draft in #142.
- 2026-11-17: decided by the owner (NEX-38), in #142.
- 2026-11-20: the changes of RFC 0005, RFC 0008 and RFC 0009 written into the text (see "Decisions"), and the citations of NoCentralDB RFC 0010 corrected to its section "Adding a device or an agent to an account", in #173 (NEX-83).
- 2026-11-21: the owner's answers to NEX-211 (crates.io pin) and NEX-204 (temporary names) written into the text.
- 2026-11-23: the owner's answer to NEX-226 (session keys in a key file) written into the text.
- 2026-11-23: the owner's answer to NEX-227 (`Engine::subscribe`'s item type, and waiting for NoCentralDB) written into the text.
- 2026-11-27: the owner's answer to NEX-240 (`nxs init` writes the first device's role record) written into the text, with RFC 0002.
- 2026-11-27: the owner's answer to NEX-205 (a space's kind is a `spaceKind` marker record written at creation) written into the text.
- 2026-11-29: the owner's answer to NEX-234 (`nxs member add --fingerprint` for another developer's device) written into the text.
- 2026-11-29: the owner's answer to NEX-206 (the flags and JSON of `nxs device join` and `nxs device pair`) written into the text.
- 2026-11-29: the owner's answer to NEX-259 (`member: null` in `nxs session start` until R16) written into the text.
- 2026-11-29: the owner's answer to NEX-265 (`complete-pairing`'s JSON; pm's `agent` mark) written into the text.
- 2026-11-29: the owner's answer to NEX-231 (`parent` is `null` until R17) written into the text.
- 2026-11-29: the owner's answer to NEX-209 (`edited` and `conflict` are `null` until NoCentralDB can inspect a space) written into the text.
- 2026-11-29: the owner's answer to NEX-208 (v1-only crates leave at the cut-over; `nxs migrate` and what it reads stay until a later release) written into the text.
- 2026-11-30: the owner's answer to NXS-275 (the JSON of `nxs device join` and `nxs device pair`, `member_id: null` until R16, a paired device's role, and the probe until the pin moves) written into the text.
- 2026-11-30: the owner's answer to NXS-225 (one error code per required space kind, `space_kind_unknown`, and `spaceMember` in ad-hoc spaces) written into the text.
- 2026-11-30: the NXS-225 codes corrected to the owner's rule: a decision needs a repository space (RFC 0003), so it is refused with `not_a_repository_space`, not `not_a_coordination_space` (NXS-280).
- 2026-11-30: the owner's answer to NXS-222 (CI builds over a scratch copy of the base lock until NoCentralDB offers a lock-against-lock check) written into the text.
- 2026-12-01: "Starting pm" says a container never runs `nxs init` or holds device keys, and that `no_key_store` names the steps a cloud session takes instead (NXS-288).
- 2026-12-03: `nxs session invitation` and `Engine::session_invitation` print a session's invitation again ("Starting pm", "Starting a role session", "The library seam", "Public surfaces this RFC brings"; NXS-309).
- 2026-12-05: the owner's answer to NXS-329 (JSON when stdout is not a terminal or with `--json`, Markdown with `--md`, a formatted screen for a person in a terminal) written into the text.
- 2026-12-05: the text brought in line with v2: `nxs account identity`, `Engine::account_identity` and the `account_identity` field of `nxs init`, `nxs device join`, `nxs device pair` and `nxs member list` ("Creating and finding a space", "Joining a further device", "The library seam", "Public surfaces this RFC brings"; NXS-294, NXS-308), and a relay's refusal in `nxs sync` and `nxs sync --status` ("Sync", "Public surfaces this RFC brings"; NXS-228), in NXS-312.
- 2026-12-05: the owner's answer to NXS-327 (`nxs init` does not report a relay's refusal; it surfaces at the first `nxs sync` and in `nxs sync --status`) written into the text.
- 2026-12-05: the text brought in line with v2: `nxs member add --tag`, `nxs member retag` and `Engine::member_retag`, the `tag` and `tag_shared` fields of `nxs member list`, and what `add`, `remove` and `retag` print ("The library seam", "Public surfaces this RFC brings"; RFC 0002, "Ticket ids"), and the error codes of `nxs sync` with no relay set (`validation`) and of `nxs account identity` on a device with no account (`not_found`) ("Creating and finding a space", "Sync", "Public surfaces this RFC brings"), in NXS-328.
- 2026-12-05: the owner's answer to NXS-326 (`nxs init` writes the line asking for `nxs prime` into the project's `AGENTS.md`, the `@AGENTS.md` import in `CLAUDE.md`, and the `agents_md` and `claude_md` fields; no hook), and to NXS-337, written into the text ("Creating and finding a space", "Public surfaces this RFC brings"; NXS-337).
- 2026-12-05: the owner's answer to NXS-339, question 1 (a usage text per module in `nxs prime`), written into "In `nxs prime`", in #373.
- 2026-12-05: the owner's answer to NXS-338 (a `CLAUDE.md` that is `AGENTS.md` is left alone and reported as `present`) written into "Creating and finding a space", in #373.
- 2026-12-07: the owner's answer to NXS-339, question 7 (every role session gets an ad-hoc space that holds its role record; NXS-342), written into "Roles in a space", "The role record", "Starting a role session" and "Ending a session's member".
- 2026-12-07: pm's own ad-hoc space, which the device that adds pm creates, written into "Starting pm", "Roles in a space" and "The role record" (NXS-342).
- 2026-12-08: `nxs session end`'s output, `--timeout` and its `conflict` refusal, as NXS-310 built them, written into "Sessions" and the command list.
- 2026-12-08: the owner's answer to NXS-372 (`nxs member remove` deletes the ad-hoc space it empties) written into "Ending a session's member".
- 2026-12-08: the owner's answer to NXS-364, question 2 (`nxs self-update` in "Public surfaces this RFC brings") written into the text.
- 2026-12-09: the owner's answer to NXS-383 (on manufakt.io's relay the first device creates the account and later devices pair in, instead of an account link) written into "Sync", "Members", "Creating and finding a space" and "What it does not do", in #414 (NXS-399).
- 2026-12-09: the owner's answer to NXS-385 (a device paired for manufakt.io gets the pairing device's role) written into "Roles in a space" and "Joining a further device".
- 2026-12-09: the owner's answer to NXS-388 (a token-gated relay, the relay token from manufakt.io's backend, `nxs sign-in` and `nxs sign-out`, the error code `sign_in_required`, manufakt.io's relay URLs, and no sign-in without a browser) and pm's decisions on NXS-402 (points 2 and 3, and option (b) for points 1 and 4: `nxs device join --leave-account`), written into "Sync", "The library seam", "The local data on disk", "Public surfaces this RFC brings" and "What it does not do", in #416 (NXS-405).
- 2026-12-09: `RelayError`, what the functions given to `Engine::with_relay` answer, named in "Public surfaces this RFC brings" (pm, NXS-403), in #417.
- 2026-12-09: the seam's and the binary's names after the cut-over, and which of v1's crates left `v2` in NXS-194, NXS-195 and NXS-354, written into "The library seam" (NXS-354).
- 2026-12-10: `nxs release-notes [VERSION]` named in "Public surfaces this RFC brings" (the owner's decision on NXS-415).
- 2026-12-12: R16 met: `nxs session start`, `complete-pairing`, `invitation`, `nxs device join` and `nxs device pair` print the member's own id from `Db::member()` and `Invitation::member()`, and `Account::origin()` replaces the probe that told a device of an account from a waiting one; the stop-gaps of NEX-259 and NXS-275 and the decisions of NEX-259 and NXS-275 that waited on them are marked as lapsed ("Joining a further device", "Starting pm", "Starting a role session", "Public surfaces this RFC brings", "What nexus-flow needs from NoCentralDB", "Decisions"; NXS-286).
- 2026-12-12: R3 met: the SDK's subscription names a change's origin and NoCentralDB publishes a test relay, so `Engine::subscribe` yields `Change { space, origin }`; the NEX-227 decision's wait is marked as lapsed ("The library seam", "What nexus-flow needs from NoCentralDB", "Decisions"; NXS-286).
