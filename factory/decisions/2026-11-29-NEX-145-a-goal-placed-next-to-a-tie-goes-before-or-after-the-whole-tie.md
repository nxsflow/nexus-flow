# 2026-11-29 · NEX-145 · A goal placed next to a tie goes before or after the whole tie

- Decided by: coder on NEX-145
- Why: RFC 0005 places a goal between the ranks of its neighbours, but two goals with one rank, as two people placing goals into one gap offline leave them, have no rank between them. So `--before` a goal of a tie takes a rank below the tie and `--after` one above it. A goal in focus without a valid rank, which only another client writes, sorts first and bounds no new rank. A neighbour that is not in focus is refused with `validation`, and one that is no goal with `goal_not_found`.
- Instead of: refusing a place next to a tie until a person moves one of its goals, or rewriting the other goal of the tie, which a move must not touch.
- Topics: goals, ranking, store, v2
