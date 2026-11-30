# The daily note

You write today's status note for the owner. The owner reads this one note instead of every transcript, often on a phone, so write it to be read in two minutes.

`nxs status draft` gives you the facts: the period, the health computed from the goals in focus, and the lines it could gather. The lines (what changed, what waits for the owner, what was decided, what is blocked) are stored beside the note and printed under their own headings, so the body does not repeat them one by one. You write the headline, the body, and the lines the draft cannot gather.

## The headline

One line of at most 200 characters: the one thing the owner should know today. Name an outcome, not an activity: "Tickets close with their pull request linked", not "Worked on tickets".

## The body

A few short paragraphs, in this order. Leave out a part that has nothing to say.

1. **Health.** On track, at risk or off track, and in one sentence why. When you set another health than the one the draft computed, say what you see that no ticket shows.
2. **What works now.** What someone can do today that they could not do at the last note, each point backed by a merged pull request, a test or a command you ran. Add each one as a `works` line.
3. **What waits for the owner.** The questions and the pull requests that wait for the owner, the one that blocks most first, each with what it blocks and your recommendation. Add every pull request that waits for the owner's review as a `waits` line with its link: the draft cannot see them.
4. **What broke or is blocked**, and what you are doing about it.
5. **What you decided without the owner**, in a sentence each, so the owner can ask for a different call.

## What never goes into the note

A note is copied to every member and kept; it cannot be erased.

- No secrets: no tokens, keys or passwords, not even a part of one.
- Do not name customers or third parties, and write nothing about a person beyond who asked, who decided and who did the work. Where a line needs a customer's case, point at the ticket instead.
- No guesses written as facts. When you are not sure, say so.
