# CONFIG

The values of this repository's factory. FACTORY says how work moves; CONFIG says with which values. Fill in every line marked *to fill in* before pm starts, and change any value the team wants different.

CONFIG is for people and agents; no command reads it. A value a command must read the same way every time, such as the base branch, lives in `nexus-flow.toml`, and CONFIG points there. A person changes CONFIG with `nxs factory edit config`, or accepts a proposal to change it.

| Setting | Value |
| --- | --- |
| Owner | *To fill in:* the person who sets the direction and approves what the merge gate reserves for them, and their login on the forge |
| Product | GENESIS, which `nxs genesis create` writes from the template |
| Tickets | `nxs ticket`, in this repository's space |
| Decisions | `nxs decision`; every session reads the ones in force with `nxs prime` |
| Questions to the owner | A ticket of type `question`, which the work it blocks depends on |
| Lanes | 2 role sessions at a time |
| A lane is free again | When pm has reviewed the pull request and it waits only for the owner, or when it is merged |
| Expedite lanes | 1, for a ticket the owner calls urgent |
| Base branch | `[git] base` in `nexus-flow.toml`. Every ticket branch starts from it, and every pull request targets it. |
| Branch per ticket | The name `nxs ticket branch <key>` prints, started from the base branch |
| Gate command | *To fill in:* the command a session runs before it asks for review, such as the project's formatter, linter and tests, and the checks the forge requires on the base branch |
| Merge rule | The merge gate: its rules in the factory space (`nxs factory show merge-gate-rules`) and the `merge-gate` check required on the base branch. Every pull request opens as a draft; pm marks it ready once reviewed. |
| Paths only the owner approves | *To fill in:* the rules in the team's CODEOWNERS file for the team's code, and one that makes the owner code owner of the merge gate's workflow. The rules of the factory need none: only a person changes them in the factory space. |
| Agent framework | *To fill in:* where pm and the role sessions run, and how pm starts, messages and ends a session |
| A new session's invitation reaches pm | As a message in the agent framework; where the framework cannot send one, as a comment on the session's ticket |
| Agent account on the forge | *To fill in:* the account the agents push and comment as, with no right to approve or to bypass the branch rules |
| Daily note | Every day at 06:00, in the time zone of the coordination space, or *to fill in* |
| Language | *To fill in:* the language of everything durable (tickets, decisions, notes, pull requests); chat follows the owner's language |

## This team's own rules

What this team adds to the factory, such as a release process or a design process, goes here.
