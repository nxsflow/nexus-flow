# 2026-12-05 · NXS-332 · The pretty checklist and index choose their counts, id lengths and order

- Decided by: coder on NXS-332
- Why: card B7 shows "9 files written" and ids as `0123…cdef` without saying which states count or how many characters stay, so the checklist counts `written` and `updated` files (those to commit), shows the space id by its first and last four characters and the account identity by its first six and last two, in full with `-v`; init's CODEOWNERS line joins the factory's and GENESIS's uncovered paths, and a created space adds a warning line for the only admin, as the Markdown says. Card B5 puts superseded decisions in a group of their own, so the index prints the decisions in force first and the superseded ones after, each group oldest first, unlike the Markdown's single list by date
- Instead of: counting every shipped file, other id lengths, a CODEOWNERS line each for the factory and GENESIS, or keeping the index in one list by date
- Topics: cli-output, nxs
