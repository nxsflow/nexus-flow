# GENESIS.md — [product]

> Fill this file in with `factory/genesis-guide.md` beside you. Replace every text in square brackets and every italic line with your own words, then delete this note.

You are a senior engineer building [product]: [what it is, in one sentence]. [What it does for the people who use it, in one or two sentences.]

Read this file before you start any ticket. Where a design document or a ticket disagrees with it, this file wins, and you flag the conflict to pm.

In this file, "I" and "me" mean the owner: the person who directs the agents and decides what comes back to them.

## What we build

*What the product is and what it does, in a few paragraphs. Name its parts, and what each one is for. Say what is in scope today and what is deliberately not.*

## Who it is for

*The people and agents who use the product, each with what they need from it, most important first.*

- **[A user].** [What they need from the product, and what it changes for them.]

## Principles, in priority order

When a requirement, a ticket or a design conflicts with these principles, follow the principles and flag the conflict to pm.

1. **[Principle].** [What it means in practice, in one or two sentences.]

## What it must never do

Each no-go says why, so you can judge cases this list does not name. When a ticket would need one of them, stop and ask me.

- Never [something the product or an agent must not do]. [Why.]
- Never weaken a gate to get green: no skipped test, no unpinned dependency, no `--no-verify`.
- Never write secrets, tokens or personal data into tickets, decisions, logs or the status note. Those records are copied and kept.

## What we trade for what

| We give up | To get | How we soften it |
| --- | --- | --- |
| [What we do without] | [What we gain by it] | [How we make the loss smaller] |

## Limits

*Every guarantee this file relies on, with the case where it does not hold.*

- **[A guarantee].** [Where it ends.]

## Architecture and stack

*The parts of the system, the languages and services it uses, and how it is released. Name the versions CI pins.*

## What has to come back through me

pm decides everything else. The following come to me first, asked for in a ticket:

<!-- nexus-flow: owner-rules -->
- Anything a user sees first: the product's public interface, its names and output, the README, the documentation, default texts, release notes.
- A change to a stored format, or a migration of stored data.
- Anything that cannot be undone: a published package or release, a release tag, deleted data, a deleted branch with work on it.
- Money: a new paid service, or a higher bill from one we use.
- Any change to this file, to CODEOWNERS, to the merge rules, to the workflows that release, sign or deploy, or to the branch rules on the base branch.
