# 2026-12-30 · NXS-638 · `nxs prime` cuts the decisions first, and lets them fill what the later steps free

- Decided by: coder on NXS-638
- Why: RFC 0013's budget lowers the decisions first and GENESIS later. Taken one by one, "the newest that fit" would be measured while GENESIS is still in full, so a large GENESIS would leave no decision at all, even after GENESIS is outlined. Where the RFC leaves it open:
  - Without topics, the decisions are cut first. The other steps (goals, GENESIS, tickets) run only while the output exceeds the budget with no decision at all, never to make room for more decisions. Then the decisions take the newest that fit in what is left. A cut after which every decision is printed is not reported.
  - With topics, the decisions are already the role's topics and `all`, as before, and the budget cuts them no further.
  - A step is listed in JSON as `{part, from, to}`. The decisions' step is `{decisions, all, newest}`, and how many are printed is `decisions_cut: {shown, of}`. The tickets' step is `{tickets, next, first three}`.
  - The "# Budget" list and the line naming how many decisions are printed count toward the budget, measured as printed, so `used` stays within `limit` whenever the parts can be lowered enough.
  - An outline is computed in the store from CommonMark. A heading's paragraph is the first one after it, outside a list or a quote. Its first sentence ends at the first `.`, `!` or `?` followed by a space or the paragraph's end. The outline is printed as a list indented by level, with the outline's top level at the left edge.
- Instead of: measuring the newest decisions that fit before the later steps, which drops every decision whenever GENESIS alone is large; cutting decisions with topics further, which the RFC does not ask for.
- Topics: factory, prime
