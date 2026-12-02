# How to fill in GENESIS.md

`factory/GENESIS.md` says what your product is: what you build, for whom, its principles, its no-gos, its trade-offs, and what comes back to you before it merges. Every agent reads it before any work, and where a ticket or a design disagrees with it, GENESIS wins. You, the owner, write it; agents may propose changes to it, and each one merges only with your approval.

`nxs genesis create` wrote GENESIS.md from a template, once, and never touches it again: from now on the file is yours. It also wrote this guide, which `nxs genesis create --update` keeps current as long as you leave it unchanged.

## How to write it

- **Write for an agent that knows nothing else.** A session reads GENESIS cold, before its ticket. Say what a newcomer to the project would need to judge a case no ticket names.
- **Say why.** A rule with its reason lets an agent decide the cases the rule does not list. A rule without one is applied word for word, or not at all.
- **Keep it short and current.** GENESIS describes the target state of the product, not its history and not a plan. When a part of it is no longer true, rewrite the passage; do not add a sentence that takes the old one back.
- **Use plain words and one term per idea.** An agent that meets two names for one thing assumes two things.
- **Speak as yourself.** The template says "I" and "me" for you, the owner, so that a rule such as "stop and ask me" leaves no doubt about who decides.

Replace every text in square brackets and every italic line. Each section below is a default: rename it, reorder it or add your own as your product needs, except the mark and its list (see "What has to come back through me").

## The sections

**The opening lines** tell the agent what it is building and for whom, in two or three sentences. Keep the sentence that says GENESIS wins over a ticket or a design: it is what makes an agent stop and flag a conflict instead of guessing.

**What we build.** The product and its parts, what each part is for, and what is deliberately out of scope. An agent uses this section to tell whether a ticket fits the product at all.

**Who it is for.** The people and agents who use the product, each with what they need from it. Order them by importance: when their needs conflict, the order decides.

**Principles, in priority order.** The few rules that decide between two good options, such as "safety before speed". Number them: when two conflict, the lower number wins. Five to seven are usually enough; a principle that never decides anything is a wish, and can go.

**What it must never do.** The no-gos, each with its reason. An agent that would need one stops and asks you. The template brings two that every factory needs: no weakened gate, and no secrets or personal data in records that are copied and kept.

**What we trade for what.** The costs you accept on purpose, each with what you get for it and how you soften it. Without this table, an agent sees only the cost and tries to remove it.

**Limits.** Every guarantee the file relies on, with the case where it does not hold. A guarantee without its limit is one an agent will rely on too far.

**Architecture and stack.** The parts of the system, the languages, the services and the versions CI pins, and how the product is released. Keep it to what an agent cannot read faster from the code.

## What has to come back through me

This section lists what pm may not decide alone: each item is a kind of work that comes back to you before it merges. The template brings five that most teams need; change them to fit your product.

The merge gate reads this list, and a script checks that every rule got a verdict. For that, the list must come out of the file the same way every time:

- **Keep the mark.** The line `<!-- nexus-flow: owner-rules -->` marks the list. It does not show when the Markdown is rendered, so take care not to delete it when you edit the section. You may rename or translate the section's heading; the mark is what counts.
- **The list follows the mark directly.** The first line after the mark that is not blank must start the list. Put any text about the rules before the mark, never between the mark and the list.
- **One rule per top-level item.** Each top-level item is one rule, with everything nested under it. Write each so that a reviewer can tell from a pull request's changes whether it applies.
- **One mark, one list.** A file with no mark, more than one mark, or a mark with no list after it has no readable rules.

When the rules cannot be read, the merge gate sends every pull request to you until the mark and its list are restored. That is safe, and it is noisy.

The merge gate reads the rules from GENESIS on the base branch, never from a pull request's head: a pull request that loosens a rule is judged by the rule it would replace.

## Keeping it under your review

GENESIS changes only through a pull request. For your approval to be required, a rule in CODEOWNERS must name you as the code owner of `factory/GENESIS.md`; `nxs genesis create` reports when no rule covers it, but never writes CODEOWNERS for you. A session can still edit GENESIS in its working tree and act on the change at once; the guard is at the merge.

When nexus-flow ships a newer template, your GENESIS stays as it is. Read the release notes, and change your file in a pull request if you want to.
