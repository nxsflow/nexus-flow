# 2026-11-30 · NXS-147 · Concurrent serves of one goal list the earliest, and --remove deletes them all

- Decided by: coder on NXS-147
- Why: RFC 0005 keeps two `serves` references to one goal written concurrently on two members and reads them as one. `show` lists, of the references of one goal kind to one goal, the first in its order (written first, then by kind, space and object id), with its label. `--remove` already deletes every live reference of that kind and target (NEX-116), so one removal takes both. A `--label` given with `--serves` replaces the goal's key and title as the label of a new reference; a second `--serves` to the goal is refused with `goal_already_served` with or without a label, so a label cannot be changed through it.
- Instead of: listing both duplicates, which `nxs ticket list --goal` and the focus count would then have to deduplicate each on their own; or relabelling on a second `--serves`, as `--cites` does, which RFC 0005's refusal leaves no room for.
- Topics: goals, references, tickets, v2
