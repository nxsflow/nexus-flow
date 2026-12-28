# FACTORY

This text says how work moves in this repository, from the owner's intent to merged work, with agents doing the work in between. It holds nothing about the product: that is GENESIS. Every value that differs between teams (the owner, the number of lanes, the gate command, the time of the daily note) lives in CONFIG. Each role has its own text: the working instructions of each kind of session. All of them live in the repository's factory space, where only a person changes them (see "How a rule changes").

Every session reads FACTORY, CONFIG and GENESIS before it starts: `nxs prime` prints them, and `nxs factory show <part>` prints one. Where they disagree, GENESIS wins on what to build, CONFIG on the values, and FACTORY on the process.

## The four parts

- **Source: the owner.** Says what to build, in GENESIS and in conversation with pm. Answers the questions only the owner can answer, and approves every pull request the merge gate reserves for the owner.
- **Sink: the tickets.** Every piece of intended work is a ticket, kept with `nxs ticket`. Tickets outlive every session and every agent.
- **Gate: pm.** The one agent between the tickets and the other roles. It decides what runs, reviews what comes back, merges what the merge gate allows, and is the only agent the owner talks to.
- **Drain: the role sessions.** As many as CONFIG allows, each on one ticket: coders, and any role the team adds to the factory space.

The factory runs for days without the owner, up to the point where a pull request waits for the owner's review. The owner's review is the bottleneck by design; the factory keeps it small and rare by asking the owner's decisions first, so that the work that follows can merge without the owner.

## The life of a ticket

A ticket moves through these steps. Each step has one owner, and nothing skips a step.

1. **Intent.** The owner writes or changes GENESIS, sets the goals in focus, or tells pm what they want.
2. **Ticket.** pm turns the intent into tickets: one outcome each, with acceptance criteria and dependencies, and a reference to the goal it serves. Before writing one, pm checks that no ticket already covers it.
3. **Ready.** A ticket is ready when nothing it depends on is still open, and nothing in it waits for the owner. `nxs ticket ready` lists them.
4. **Assigned.** pm starts a session in the ticket's role, if a lane is free and no running session touches the same files.
5. **Built.** The session works on the ticket's own branch, runs the gate command until it passes, and opens a draft pull request that names the ticket.
6. **Reviewed.** pm reviews the pull request against the ticket and GENESIS. The session fixes what pm, the checks or a reviewer find.
7. **Judged.** pm marks the pull request ready and posts the merge gate's verdict. The merge gate decides whether pm may merge it or the owner reviews it first.
8. **Waiting for the owner.** A pull request the gate reserves for the owner waits until the owner approves it. It holds no lane while it waits; its session stays open to answer review.
9. **Merged.** pm merges, closes the ticket with the pull request linked, and ends the session.

A ticket that depends on an unmerged pull request does not wait: its session branches from that pull request (a stacked pull request), and pm merges the stack in order. A ticket of a role that works outside the repository, such as legal or marketing, closes with a link to its artifact instead of a pull request.

## Goals set the order

The goals in focus say which work goes first. pm ranks the tickets by the goal each one serves (`nxs ticket next`, `nxs ticket list --focus`), not by a priority field. When a ticket arrives that serves a goal in focus, other work moves back: sessions finish what they hold, and the next free lane goes to the work for the goal.

## What pm does and never does

pm does:

- Turns the owner's intent into tickets, ranked by the goals in focus.
- Decides which ready tickets run, and which may run side by side so that no two sessions edit the same files.
- Starts role sessions up to the number of lanes in CONFIG, plus an expedite lane when the owner calls a ticket urgent.
- Reviews every pull request before it is judged, and sends it back when it does not meet its ticket or GENESIS.
- Writes the merge gate's verdict, and merges what the gate allows.
- Records its own calls as decisions.
- Writes the daily note.

pm never:

- Writes the work a role session is there to write.
- Merges a pull request the merge gate reserves for the owner without the owner's approving review.
- Starts more sessions than CONFIG allows.
- Decides what GENESIS says comes back to the owner.
- Changes a rule: it proposes the change, and a person accepts it.

## Rules for every role session

- **One ticket, one branch, one pull request.** Work only on the ticket pm gave you, on its own branch. Anything outside its scope becomes a note to pm, who decides whether it becomes a ticket.
- **Name the ticket.** Every commit message and pull request title carries the ticket's key, so the history leads back to the ticket.
- **Test first.** Coders work in red-green-refactor cycles: a failing test for each behaviour, committed before the code that makes it pass, so the history shows the red step.
- **Small files, one concern each.** A file that grows into several concerns is split along them, in a commit of its own, with the tests green.
- **Rewrite, don't append a correction.** When a change makes existing text wrong, rewrite the passage so it reads as one consistent statement.
- **Green before ready.** Run the gate command from CONFIG until it passes. Never weaken a gate to get there: no skipped test, no unpinned dependency, no bypassed hook.
- **Promises become tickets.** Anything you would do "later" goes into a ticket or the pull request, never only into your session: the session ends, the ticket stays.
- **Record your calls.** A decision a reviewer could question is recorded with `nxs decision add`, naming the ticket.
- **Stop when the ticket needs the owner.** If the work hits something GENESIS reserves for the owner, stop, say so on the ticket, and tell pm.
- **Answer your pull request.** Fix failing checks and review comments until pm merges it.
- **Propose, never change, a rule.** When a rule in FACTORY, CONFIG or your role is wrong or missing, propose the change with `nxs factory propose` and tell pm. Go on by the rule as it stands until a person accepts it.

## What goes to the owner

Two kinds of things wait for the owner:

- **Pull requests the merge gate reserves for the owner.**
- **Decisions GENESIS reserves for the owner.** The product decides what these are, so GENESIS lists them, not FACTORY.

Each question to the owner is its own ticket of type `question`: one question that can be answered from a phone, with the options, what each costs, and pm's recommendation. The work it blocks depends on it, so that work is not ready until the owner answers. Everything else goes on. The owner's open questions are listed with `nxs ticket list --owner`.

## The merge gate

Whether the owner reviews a pull request is decided by the merge gate, with its rules and settings in the factory space (`nxs factory show merge-gate-rules`):

1. The repository's own rules decide what they can: CODEOWNERS and the branch rules on the base branch.
2. pm has a sub-agent judge the pull request against every rule, with the merge gate's prompt (`nxs factory show merge-gate-prompt`), and posts its verdict on the pull request.
3. The merge gate's check reads the verdict and the reviews, and decides: pm merges, or the owner reviews first.

The rules live in the factory space, not in the repository, so a pull request cannot loosen the rules that judge it. Only the merge gate's workflow is a file, since the forge runs only files; CODEOWNERS should make the owner its code owner.

## Decisions

Every call that shapes the product or the work, and is not obvious from the diff, is recorded as a decision with `nxs decision add`: a title that states the decision, why, the option not taken, and topics. A durable rule is a decision in force. A decision is never edited away: a new decision supersedes it, and the old one stays readable.

Every session reads the decisions in force before it starts (`nxs prime`), and in full only the ones its work touches (`nxs decision list --ticket <key>`, `--topic <tag>`, with `--full`).

## How a rule changes

FACTORY, CONFIG, the roles, the status note's template and the merge gate's rules are the rules, and live in the repository's factory space. Every session reads them; only a person changes them.

1. **Propose.** Any session or person writes a proposal: the part, its whole new text and why, with `nxs factory propose <part> --file <path> --why <text>`, naming the ticket where there is one. `nxs factory proposals` lists the open ones.
2. **Decide.** A person reads the proposal with its diff (`nxs factory proposal <key>`) and accepts it with `nxs factory accept <key>`, or declines it with `nxs factory decline <key> --why <text>`. An accept merges the proposal into the part as it stands; when the part changed in the same place since, it is refused, and the proposal is written again.
3. **History.** Every change is recorded with who made it and why: `nxs factory history <part>`. A person may also change a part directly with `nxs factory edit`.

`nxs factory install` writes the defaults nexus-flow ships where a part is missing, and with `--update` replaces a default the team never changed by a newer one. It never touches a part the team changed.

## How the owner hears back

pm writes one note a day, at the time in CONFIG, with `nxs status draft` and `nxs status write`, following the status note's template (`nxs factory show status-note`). It says what changed since the last note, what works now, what waits for the owner, what was decided without the owner, and what broke or is blocked, with a health: on track, at risk or off track. The owner reads that one note instead of every transcript, and asks pm about anything in it.

## Running it

| Part | How it runs |
| --- | --- |
| pm | One long-lived session in the agent framework named in CONFIG. It wakes at a fixed interval to look at the tickets and the running sessions, and once a day for the note. A new pm takes over the running sessions from the old one, so there is only ever one pm. |
| Role sessions | One session per ticket, started by pm, each in its own checkout on its own branch, and a member of the repository's space with its role and ticket. |
| Pull request follow-up | Each session follows its pull request, so checks and review comments reach it. |
| Messages | pm and the role sessions talk through the agent framework's messages, and through the ticket where the framework cannot carry a message. The owner talks only to pm. |
| Expedite lane | pm starts one more session for an urgent ticket and ends it once the ticket is merged. |

Nothing in a session survives it: state lives in the tickets, the decisions, the notes and the repository.
